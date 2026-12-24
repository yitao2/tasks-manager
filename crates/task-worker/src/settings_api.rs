//! 系统设置、备份状态和运维 Runbook 的只读 API。

use serde::{Deserialize, Serialize};
use topcoat::{
    Result,
    context::Cx,
    router::{Body, StatusCode, response::Response, route},
};
use worker::send::{IntoSendFuture, SendWrapper};

use crate::identity_repository::authenticate_current_session;
use teamwork_identity_domain::SessionPurpose;

/// Wrangler D1 migration ledger 中的一条已应用迁移。
#[derive(Deserialize)]
struct AppliedMigrationRow {
    name: String,
}

/// 系统设置页的只读运行状态。
#[derive(Serialize)]
pub struct SettingsStatusResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// TeamWork Worker crate 版本。
    pub app_version: &'static str,
    /// 构建时注入的 Git commit；未注入时为 unknown。
    pub build_commit: &'static str,
    /// 构建时注入的部署环境；未注入时为 unknown。
    pub deployment_environment: &'static str,
    /// Worker compatibility date。
    pub compatibility_date: &'static str,
    /// 当前 D1 DB binding 是否可用。
    pub database_binding_available: bool,
    /// 已应用的迁移名称。
    pub applied_migrations: Vec<String>,
    /// 最新应用迁移名称；尚未应用迁移时为空。
    pub latest_migration: Option<String>,
}

/// 外部加密备份登记状态；Worker 不保存或读取备份文件。
#[derive(Serialize)]
pub struct BackupStatusResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 外部备份 manifest 是否已登记到应用侧。
    pub manifest_registered: bool,
    /// 最近一次备份的 UTC 时间；未登记时为空。
    pub last_backup_at: Option<String>,
    /// 加密制品名称；未登记时为空。
    pub encrypted_artifact_name: Option<String>,
    /// 最近一次密文校验状态。
    pub verification_status: &'static str,
    /// 最近一次恢复演练时间；未登记时为空。
    pub last_restore_drill_at: Option<String>,
    /// 说明当前页面可确认的状态边界。
    pub notice: &'static str,
}

/// 安全备份/恢复 Runbook 的只读引用。
#[derive(Serialize)]
pub struct BackupRunbookResponse {
    /// 请求是否成功。
    pub ok: bool,
    /// 版本化运维文档在仓库中的路径。
    pub document_path: &'static str,
    /// 远程逻辑备份辅助脚本路径。
    pub backup_script: &'static str,
    /// 密文完整性核验脚本路径。
    pub verify_script: &'static str,
    /// 仅限本地 D1 的隔离恢复演练脚本路径。
    pub local_restore_script: &'static str,
    /// 手动运维步骤。
    pub steps: Vec<&'static str>,
    /// 不得通过浏览器触发的操作。
    pub restricted_operations: Vec<&'static str>,
    /// 重要安全提示。
    pub notice: &'static str,
}

async fn authorize_system_admin(cx: &Cx) -> std::result::Result<i64, (StatusCode, &'static str)> {
    let session = match authenticate_current_session(cx, SessionPurpose::BusinessApi).await {
        Ok(Some(session)) => session,
        Ok(None) => return Err((StatusCode::UNAUTHORIZED, "unauthenticated")),
        Err(_) => {
            return Err((
                StatusCode::SERVICE_UNAVAILABLE,
                "authentication_unavailable",
            ));
        }
    };
    match super::audit_api::has_global_audit_permission(cx, session.user_id, "system:admin").await {
        Ok(true) => Ok(session.user_id),
        Ok(false) => Err((StatusCode::FORBIDDEN, "permission_denied")),
        Err(_) => Err((
            StatusCode::SERVICE_UNAVAILABLE,
            "settings_service_unavailable",
        )),
    }
}

fn json_response<T: Serialize>(value: &T) -> Result<Response> {
    let body =
        serde_json::to_string(value).map_err(|_| topcoat::Error::msg("系统设置响应序列化失败"))?;
    Response::builder()
        .status(StatusCode::OK)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Cache-Control", "private, no-store")
        .body(Body::from(body))
        .map_err(|_| topcoat::Error::msg("系统设置响应构建失败"))
}

fn admin_error_response(status: StatusCode, error: &'static str) -> Result<Response> {
    super::audit_api::error_response(status, error)
}

/// 读取非敏感应用构建信息和当前 D1 migration ledger。
#[route(GET "/api/admin/settings/status")]
pub async fn settings_status(cx: &Cx) -> Result<Response> {
    if let Err((status, error)) = authorize_system_admin(cx).await {
        return admin_error_response(status, error);
    }
    let db = match topcoat_cloudflare::env(cx).d1("DB") {
        Ok(db) => SendWrapper::new(db),
        Err(_) => {
            return admin_error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "settings_service_unavailable",
            );
        }
    };
    let result = match db
        .prepare("SELECT name FROM d1_migrations ORDER BY id ASC LIMIT 100")
        .all()
        .into_send()
        .await
    {
        Ok(result) => result,
        Err(_) => {
            return admin_error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "migration_ledger_unavailable",
            );
        }
    };
    let migrations = match result.results::<AppliedMigrationRow>() {
        Ok(rows) => rows.into_iter().map(|row| row.name).collect::<Vec<_>>(),
        Err(_) => {
            return admin_error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                "migration_ledger_unavailable",
            );
        }
    };
    let response = SettingsStatusResponse {
        ok: true,
        app_version: env!("CARGO_PKG_VERSION"),
        build_commit: option_env!("GITHUB_SHA").unwrap_or("unknown"),
        deployment_environment: option_env!("TEAMWORK_ENV").unwrap_or("unknown"),
        compatibility_date: "2026-10-03",
        database_binding_available: true,
        latest_migration: migrations.last().cloned(),
        applied_migrations: migrations,
    };
    json_response(&response)
}

/// 返回外部备份登记状态；不扫描介质、不返回文件、密钥或签名 URL。
#[route(GET "/api/admin/backup/status")]
pub async fn backup_status(cx: &Cx) -> Result<Response> {
    if let Err((status, error)) = authorize_system_admin(cx).await {
        return admin_error_response(status, error);
    }
    json_response(&BackupStatusResponse {
        ok: true,
        manifest_registered: false,
        last_backup_at: None,
        encrypted_artifact_name: None,
        verification_status: "not_registered",
        last_restore_drill_at: None,
        notice: "Worker 未连接外部备份介质或 manifest registry；此状态仅表示应用侧没有登记记录，不代表受控运维介质中不存在备份。",
    })
}

/// 返回版本化备份/恢复说明；远程破坏性操作仍须独立运维授权。
#[route(GET "/api/admin/backup/runbook")]
pub async fn backup_runbook(cx: &Cx) -> Result<Response> {
    if let Err((status, error)) = authorize_system_admin(cx).await {
        return admin_error_response(status, error);
    }
    json_response(&BackupRunbookResponse {
        ok: true,
        document_path: "docs/ADMIN-SETTINGS-AND-BACKUP-RESTORE-SPEC.md",
        backup_script: "crates/task-worker/scripts/backup-d1.sh",
        verify_script: "crates/task-worker/scripts/verify-d1-backup.sh",
        local_restore_script: "crates/task-worker/scripts/restore-d1-local.sh",
        steps: vec![
            "在受控终端确认目标 D1 环境、production backend、Time Travel bookmark 和 migration ledger。",
            "在维护窗口执行 Wrangler 逻辑导出；明文只允许留在权限受限的临时目录。",
            "使用仓库外保管的 Age 私钥完成加密，并校验密文和解密流 SHA-256。",
            "将密文复制到与生产 Cloudflare 账号/数据库分离的受控介质，并人工登记 manifest。",
            "恢复演练优先导入新的本地或独立 D1；核对 migration ledger、关键关系和抽样统计。",
            "恢复完成后保存恢复前后 bookmark、核对结果与复核记录。",
        ],
        restricted_operations: vec![
            "浏览器远程 D1 导出、导入或 Time Travel restore。",
            "Worker 内保存 Cloudflare API Token 或 Age 私钥。",
            "创建远程 D1、切换生产 binding、执行远程 migration 或部署。",
            "将 SQL 明文、密文备份或私钥写入 Git、公开 Release 或普通 CI artifact。",
        ],
        notice: "本页面只读，不执行远程 D1 命令、不读取或返回密钥、不提供备份下载。远程数据库操作、生产 binding 切换和部署均须单独明确授权。",
    })
}
