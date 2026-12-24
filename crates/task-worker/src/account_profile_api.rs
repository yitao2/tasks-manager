//! 系统管理员账号资料更新 API。

use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{StatusCode, content::Json, raw_path_params, route},
};
use worker::{
    d1::D1Type,
    send::{IntoSendFuture, SendWrapper},
};

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

/// PATCH 请求中未提供的字段保持原值；显式 null/空邮箱用于清除邮箱。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateAccountProfileRequest {
    display_name: Option<String>,
    email: Option<Option<String>>,
}

/// 账号资料更新 API 响应。
#[derive(Debug, Serialize)]
pub struct AccountProfileMutationResponse {
    /// 操作是否成功。
    pub ok: bool,
    /// 稳定错误标识；成功时为空。
    pub error: Option<&'static str>,
    /// 被更新的用户 ID。
    pub user_id: Option<i64>,
    /// 是否实际写入了资料变化。
    pub changed: bool,
}

#[derive(Deserialize)]
struct AccountProfileContextRow {
    actor_allowed: i64,
    target_id: Option<i64>,
    target_status: Option<String>,
    current_display_name: Option<String>,
    current_email: Option<String>,
    email_taken: Option<i64>,
}

fn response(
    status: StatusCode,
    error: Option<&'static str>,
    user_id: Option<i64>,
    changed: bool,
) -> (StatusCode, Json<AccountProfileMutationResponse>) {
    (
        status,
        Json(AccountProfileMutationResponse {
            ok: error.is_none(),
            error,
            user_id,
            changed,
        }),
    )
}

/// 从当前显式路由中读取正整数用户 ID。
fn path_user_id(cx: &Cx) -> Option<i64> {
    raw_path_params(cx).find_map(|(parameter, value)| {
        (parameter == "user_id")
            .then(|| value.as_str().parse::<i64>().ok())
            .flatten()
            .filter(|value| *value > 0)
    })
}

type NormalizedProfileUpdate = (bool, String, bool, Option<String>);

fn normalize_request(
    request: UpdateAccountProfileRequest,
) -> std::result::Result<NormalizedProfileUpdate, &'static str> {
    let update_display_name = request.display_name.is_some();
    let update_email = request.email.is_some();
    if !update_display_name && !update_email {
        return Err("no_profile_fields");
    }

    let display_name = match request.display_name {
        Some(value) => {
            let value = value.trim();
            if value.is_empty()
                || value.chars().count() > 120
                || value.chars().any(char::is_control)
            {
                return Err("invalid_display_name");
            }
            value.to_owned()
        }
        None => String::new(),
    };

    let email = request
        .email
        .flatten()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if email
        .as_ref()
        .is_some_and(|value| value.len() > 320 || value.chars().any(char::is_whitespace))
    {
        return Err("invalid_email");
    }

    Ok((update_display_name, display_name, update_email, email))
}

fn optional_text(value: Option<&str>) -> D1Type<'_> {
    match value {
        Some(value) => D1Type::Text(value),
        None => D1Type::Null,
    }
}

/// 仅系统管理员可更新非归档账号的显示名称和邮箱。
///
/// 用户名、密码、状态、汇报关系、角色及成员关系均不接受此端点修改。
#[route(PATCH "/api/admin/users/{user_id}")]
pub async fn update_admin_user_profile(
    cx: &Cx,
    Json(request): Json<UpdateAccountProfileRequest>,
) -> Result<(StatusCode, Json<AccountProfileMutationResponse>)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => {
            return Ok(response(
                StatusCode::UNAUTHORIZED,
                Some("unauthenticated"),
                None,
                false,
            ));
        }
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("authentication_unavailable"),
                None,
                false,
            ));
        }
    };

    let target_user_id = match path_user_id(cx) {
        Some(value) => value,
        None => {
            return Ok(response(
                StatusCode::BAD_REQUEST,
                Some("invalid_user_id"),
                None,
                false,
            ));
        }
    };
    let (update_display_name, display_name, update_email, email) = match normalize_request(request)
    {
        Ok(values) => values,
        Err(error) => {
            return Ok(response(
                StatusCode::BAD_REQUEST,
                Some(error),
                Some(target_user_id),
                false,
            ));
        }
    };

    let actor_value = session.user_id.to_string();
    let target_value = target_user_id.to_string();
    let actor = D1Type::Text(actor_value.as_str());
    let target = D1Type::Text(target_value.as_str());
    let email_value = optional_text(email.as_deref());

    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("account_profile_unavailable"),
                Some(target_user_id),
                false,
            ));
        }
    };

    let context = match db
        .prepare(
            "SELECT EXISTS (SELECT 1 FROM users actor JOIN user_roles actor_role ON actor_role.user_id = actor.id JOIN roles actor_role_definition ON actor_role_definition.id = actor_role.role_id JOIN role_permissions actor_permission ON actor_permission.role_id = actor_role_definition.id JOIN permissions permission_definition ON permission_definition.id = actor_permission.permission_id WHERE actor.id = ?1 AND actor.status = 'active' AND actor_role.scope_type = 'global' AND actor_role.scope_id IS NULL AND actor_role.revoked_at IS NULL AND actor_role_definition.role_key = 'system_admin' AND permission_definition.permission_key = 'user:update:all') AS actor_allowed, target.id AS target_id, target.status AS target_status, target.display_name AS current_display_name, target.email AS current_email, EXISTS (SELECT 1 FROM users other WHERE other.email = ?3 AND other.id <> ?2) AS email_taken FROM (SELECT 1) AS singleton LEFT JOIN users target ON target.id = ?2",
        )
        .bind_refs([&actor, &target, &email_value])
    {
        Ok(statement) => match statement
            .first::<AccountProfileContextRow>(None)
            .into_send()
            .await
        {
            Ok(Some(row)) => row,
            _ => {
                return Ok(response(
                    StatusCode::SERVICE_UNAVAILABLE,
                    Some("account_profile_unavailable"),
                    Some(target_user_id),
                    false,
                ));
            }
        },
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("account_profile_unavailable"),
                Some(target_user_id),
                false,
            ));
        }
    };

    if context.actor_allowed == 0 {
        return Ok(response(
            StatusCode::FORBIDDEN,
            Some("permission_denied"),
            Some(target_user_id),
            false,
        ));
    }
    if context.target_id.is_none() {
        return Ok(response(
            StatusCode::NOT_FOUND,
            Some("user_not_found"),
            Some(target_user_id),
            false,
        ));
    }
    if context.target_status.as_deref() == Some("archived") {
        return Ok(response(
            StatusCode::CONFLICT,
            Some("archived_account_immutable"),
            Some(target_user_id),
            false,
        ));
    }
    if !matches!(
        context.target_status.as_deref(),
        Some("pending" | "active" | "disabled")
    ) {
        return Ok(response(
            StatusCode::CONFLICT,
            Some("account_state_conflict"),
            Some(target_user_id),
            false,
        ));
    }
    if update_email && context.email_taken.unwrap_or_default() != 0 {
        return Ok(response(
            StatusCode::CONFLICT,
            Some("email_already_exists"),
            Some(target_user_id),
            false,
        ));
    }

    let display_name_unchanged = !update_display_name
        || context.current_display_name.as_deref() == Some(display_name.as_str());
    let email_unchanged = !update_email || context.current_email.as_deref() == email.as_deref();
    if display_name_unchanged && email_unchanged {
        return Ok(response(StatusCode::OK, None, Some(target_user_id), false));
    }

    let now_millis = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let now_millis = i64::try_from(now_millis).unwrap_or(i64::MAX);
    let now_text = now_millis.to_string();
    let now = D1Type::Text(now_text.as_str());
    let update_display_name_value = D1Type::Text(if update_display_name { "1" } else { "0" });
    let display_name_value = D1Type::Text(display_name.as_str());
    let update_email_value = D1Type::Text(if update_email { "1" } else { "0" });

    let update = match db
        .prepare(include_str!(
            "../../identity-domain/queries/auth_admin_account_profile_update.sql"
        ))
        .bind_refs([
            &update_display_name_value,
            &display_name_value,
            &update_email_value,
            &email_value,
            &now,
            &target,
            &actor,
        ]) {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("account_profile_unavailable"),
                Some(target_user_id),
                false,
            ));
        }
    };
    let audit = match db
        .prepare(include_str!(
            "../../identity-domain/queries/auth_admin_account_profile_update_audit.sql"
        ))
        .bind_refs([
            &actor,
            &target,
            &now,
            &update_display_name_value,
            &update_email_value,
        ]) {
        Ok(statement) => statement,
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("account_profile_unavailable"),
                Some(target_user_id),
                false,
            ));
        }
    };

    let results = match db.batch(vec![update, audit]).into_send().await {
        Ok(results) => results,
        Err(_) => {
            return Ok(response(
                StatusCode::SERVICE_UNAVAILABLE,
                Some("account_profile_unavailable"),
                Some(target_user_id),
                false,
            ));
        }
    };
    if results.len() != 2 || results.iter().any(|result| !result.success()) {
        return Ok(response(
            StatusCode::SERVICE_UNAVAILABLE,
            Some("account_profile_unavailable"),
            Some(target_user_id),
            false,
        ));
    }

    let updated = results[0]
        .meta()
        .map_err(|_| topcoat::Error::msg("读取账号资料更新结果失败"))?
        .and_then(|meta| meta.changes)
        .unwrap_or_default();
    let audited = results[1]
        .meta()
        .map_err(|_| topcoat::Error::msg("读取账号资料审计结果失败"))?
        .and_then(|meta| meta.changes)
        .unwrap_or_default();

    if updated == 0 && audited == 0 {
        return Ok(response(
            StatusCode::CONFLICT,
            Some("account_profile_conflict"),
            Some(target_user_id),
            false,
        ));
    }
    if updated != 1 || audited != 1 {
        return Ok(response(
            StatusCode::SERVICE_UNAVAILABLE,
            Some("account_profile_unavailable"),
            Some(target_user_id),
            false,
        ));
    }

    Ok(response(StatusCode::OK, None, Some(target_user_id), true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_patch_preserves_omitted_fields_and_clears_explicit_email() {
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: Some("  Team Worker  ".to_owned()),
                email: None,
            }),
            Ok((true, "Team Worker".to_owned(), false, None))
        );
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: None,
                email: Some(Some("   ".to_owned())),
            }),
            Ok((false, String::new(), true, None))
        );
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: None,
                email: Some(None),
            }),
            Ok((false, String::new(), true, None))
        );
    }

    #[test]
    fn profile_patch_rejects_empty_unknown_length_and_control_values() {
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: Some("   ".to_owned()),
                email: None,
            }),
            Err("invalid_display_name")
        );
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: Some("x".repeat(121)),
                email: None,
            }),
            Err("invalid_display_name")
        );
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: None,
                email: Some(Some("x".repeat(321))),
            }),
            Err("invalid_email")
        );
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: None,
                email: Some(Some("bad\nemail".to_owned())),
            }),
            Err("invalid_email")
        );
        assert_eq!(
            normalize_request(UpdateAccountProfileRequest {
                display_name: None,
                email: None,
            }),
            Err("no_profile_fields")
        );
    }
}
