#!/usr/bin/env python3
"""Apply the reviewed project planned-date-range implementation before Rustfmt/CI."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def replace_once(path: str, old: str, new: str, label: str) -> None:
    target = ROOT / path
    content = target.read_text(encoding="utf-8")
    if new in content:
        if old in content:
            raise RuntimeError(f"{label}: both old and new text exist")
        return
    count = content.count(old)
    if count != 1:
        raise RuntimeError(f"{label}: expected exactly one match, found {count}")
    target.write_text(content.replace(old, new, 1), encoding="utf-8")


service = "crates/identity-application/src/organization_resource_lifecycle.rs"
replace_once(service,
"""        name: &str,
        description: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 归档项目并永久终止其成员和 Project Scope 授权。""",
"""        name: &str,
        description: Option<&str>,
        planned_start_date: Option<&str>,
        planned_end_date: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError>;

    /// 归档项目并永久终止其成员和 Project Scope 授权。""",
"project repository update port")
replace_once(service,
"""    /// 项目说明。
    pub description: Option<&'a str>,
    /// 可选的初始项目负责人；仅系统管理员可指定。""",
"""    /// 项目说明。
    pub description: Option<&'a str>,
    /// 计划开始日期（YYYY-MM-DD）；未设置时为空。
    pub planned_start_date: Option<&'a str>,
    /// 计划结束日期（YYYY-MM-DD）；未设置时为空。
    pub planned_end_date: Option<&'a str>,
    /// 可选的初始项目负责人；仅系统管理员可指定。""",
"project create command date fields")
replace_once(service,
"""    /// 项目说明。
    pub description: Option<&'a str>,
}

/// 资源生命周期用例失败原因。""",
"""    /// 项目说明。
    pub description: Option<&'a str>,
    /// 计划开始日期（YYYY-MM-DD）；未设置时为空。
    pub planned_start_date: Option<&'a str>,
    /// 计划结束日期（YYYY-MM-DD）；未设置时为空。
    pub planned_end_date: Option<&'a str>,
}

/// 资源生命周期用例失败原因。""",
"project update command date fields")
replace_once(service,
"""        validate_name(command.name)?;
        validate_description(command.description)?;
        let authorization = self.load_authorization(actor_id).await?;
        let is_admin = is_system_admin(&authorization);""",
"""        validate_name(command.name)?;
        validate_description(command.description)?;
        validate_project_schedule(command.planned_start_date, command.planned_end_date)?;
        let authorization = self.load_authorization(actor_id).await?;
        let is_admin = is_system_admin(&authorization);""",
"project create date validation")
replace_once(service,
"""        self.resource_repository
            .create_project_atomic(actor_id, command, now)
            .await
            .map_err(map_repository_error)
    }

    /// 修改 active 项目名称/说明；项目 key 和 team_id 不允许修改。""",
"""        let normalized_command = CreateProjectCommand {
            planned_start_date: normalize_project_date(command.planned_start_date),
            planned_end_date: normalize_project_date(command.planned_end_date),
            ..command
        };
        self.resource_repository
            .create_project_atomic(actor_id, normalized_command, now)
            .await
            .map_err(map_repository_error)
    }

    /// 修改 active 项目名称/说明和计划日期；项目 key 和 team_id 不允许修改。""",
"normalized project create command")
replace_once(service,
"""        validate_name(command.name)?;
        validate_description(command.description)?;
        let authorization = self.load_authorization(actor_id).await?;
        let project_team_id = self""",
"""        validate_name(command.name)?;
        validate_description(command.description)?;
        validate_project_schedule(command.planned_start_date, command.planned_end_date)?;
        let authorization = self.load_authorization(actor_id).await?;
        let project_team_id = self""",
"project update date validation")
replace_once(service,
"""                command.name.trim(),
                normalize_description(command.description),
                now,
            )""",
"""                command.name.trim(),
                normalize_description(command.description),
                normalize_project_date(command.planned_start_date),
                normalize_project_date(command.planned_end_date),
                now,
            )""",
"project update date repository args")
replace_once(service,
"""fn normalize_description(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

fn is_system_admin""",
"""fn normalize_description(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

fn normalize_project_date(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|date| !date.is_empty())
}

fn validate_project_schedule(
    planned_start_date: Option<&str>,
    planned_end_date: Option<&str>,
) -> Result<(), OrganizationResourceError> {
    let start = normalize_project_date(planned_start_date);
    let end = normalize_project_date(planned_end_date);
    if start.is_some_and(|date| !is_valid_project_date(date))
        || end.is_some_and(|date| !is_valid_project_date(date))
        || matches!((start, end), (Some(start), Some(end)) if start > end)
    {
        return Err(OrganizationResourceError::InvalidInput);
    }
    Ok(())
}

fn is_valid_project_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let Some(year) = parse_project_date_part(&bytes[0..4]) else {
        return false;
    };
    let Some(month) = parse_project_date_part(&bytes[5..7]) else {
        return false;
    };
    let Some(day) = parse_project_date_part(&bytes[8..10]) else {
        return false;
    };
    if year == 0 || !(1..=12).contains(&month) {
        return false;
    }
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days_in_month).contains(&day)
}

fn parse_project_date_part(bytes: &[u8]) -> Option<u32> {
    bytes.iter().try_fold(0_u32, |value, byte| {
        if !byte.is_ascii_digit() {
            return None;
        }
        Some(value * 10 + u32::from(*byte - b'0'))
    })
}

fn is_system_admin""",
"project date validators")
replace_once(service,
"""fn map_repository_error(error: OrganizationResourceRepositoryError) -> OrganizationResourceError {
    match error {
        OrganizationResourceRepositoryError::NotFound => OrganizationResourceError::NotFound,
        OrganizationResourceRepositoryError::Conflict => OrganizationResourceError::Conflict,
        OrganizationResourceRepositoryError::Forbidden => OrganizationResourceError::Forbidden,
        OrganizationResourceRepositoryError::Unavailable => {
            OrganizationResourceError::StorageUnavailable
        }
    }
}
""",
"""fn map_repository_error(error: OrganizationResourceRepositoryError) -> OrganizationResourceError {
    match error {
        OrganizationResourceRepositoryError::NotFound => OrganizationResourceError::NotFound,
        OrganizationResourceRepositoryError::Conflict => OrganizationResourceError::Conflict,
        OrganizationResourceRepositoryError::Forbidden => OrganizationResourceError::Forbidden,
        OrganizationResourceRepositoryError::Unavailable => {
            OrganizationResourceError::StorageUnavailable
        }
    }
}

#[cfg(test)]
mod project_schedule_tests {
    use super::{normalize_project_date, validate_project_schedule, OrganizationResourceError};

    #[test]
    fn accepts_optional_and_valid_gregorian_project_dates() {
        assert_eq!(validate_project_schedule(None, None), Ok(()));
        assert_eq!(validate_project_schedule(Some(""), Some(" ")), Ok(()));
        assert_eq!(
            validate_project_schedule(Some(" 2024-02-29 "), Some("2024-03-01")),
            Ok(())
        );
        assert_eq!(validate_project_schedule(None, Some("2026-12-31")), Ok(()));
        assert_eq!(
            normalize_project_date(Some(" 2026-01-01 ")),
            Some("2026-01-01")
        );
    }

    #[test]
    fn rejects_invalid_gregorian_dates_and_reversed_ranges() {
        for invalid in [
            "0000-01-01",
            "1900-02-29",
            "2025-02-29",
            "2026-13-01",
            "2026-04-31",
            "2026/04/30",
            "2026-4-30",
            "2026-01-01T00:00:00Z",
        ] {
            assert_eq!(
                validate_project_schedule(Some(invalid), None),
                Err(OrganizationResourceError::InvalidInput),
                "date must be a real YYYY-MM-DD calendar day: {invalid}"
            );
        }
        assert_eq!(
            validate_project_schedule(Some("2026-12-02"), Some("2026-12-01")),
            Err(OrganizationResourceError::InvalidInput)
        );
    }
}
""",
"project date validation tests")

api = "crates/task-worker/src/organization_resource_api.rs"
replace_once(api,
"""    /// 项目说明。
    pub description: Option<String>,
    /// 可选初始项目负责人；仅系统管理员可指定。""",
"""    /// 项目说明。
    pub description: Option<String>,
    /// 计划开始日期（YYYY-MM-DD）；未设置时为空。
    pub planned_start_date: Option<String>,
    /// 计划结束日期（YYYY-MM-DD）；未设置时为空。
    pub planned_end_date: Option<String>,
    /// 可选初始项目负责人；仅系统管理员可指定。""",
"project create request date fields")
replace_once(api,
"""    /// 新项目说明。
    pub description: Option<String>,
}

fn response(""",
"""    /// 新项目说明。
    pub description: Option<String>,
    /// 新计划开始日期（YYYY-MM-DD）；未设置时为空。
    pub planned_start_date: Option<String>,
    /// 新计划结束日期（YYYY-MM-DD）；未设置时为空。
    pub planned_end_date: Option<String>,
}

fn response(""",
"project update request date fields")
replace_once(api,
"""                name: &input.name,
                description: input.description.as_deref(),
                initial_project_leader_id: input.initial_project_leader_id,""",
"""                name: &input.name,
                description: input.description.as_deref(),
                planned_start_date: input.planned_start_date.as_deref(),
                planned_end_date: input.planned_end_date.as_deref(),
                initial_project_leader_id: input.initial_project_leader_id,""",
"project create API command mapping")
replace_once(api,
"""                expected_version: input.expected_version,
                name: &input.name,
                description: input.description.as_deref(),
            },
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),""",
"""                expected_version: input.expected_version,
                name: &input.name,
                description: input.description.as_deref(),
                planned_start_date: input.planned_start_date.as_deref(),
                planned_end_date: input.planned_end_date.as_deref(),
            },
            now_ms(),
        )
        .await
    {
        Ok(()) => Ok(response(StatusCode::OK, true, None)),""",
"project update API command mapping")

repository = "crates/task-worker/src/organization_resource_repository.rs"
replace_once(repository,
"""            name,
            description,
            initial_project_leader_id,
        } = command;""",
"""            name,
            description,
            planned_start_date,
            planned_end_date,
            initial_project_leader_id,
        } = command;""",
"project create repository destructure")
replace_once(repository,
"""        let name = D1Type::Text(name);
        let description = optional_text(description);
        let initial_leader_value""",
"""        let name = D1Type::Text(name);
        let description = optional_text(description);
        let planned_start = optional_text(planned_start_date);
        let planned_end = optional_text(planned_end_date);
        let initial_leader_value""",
"project create repository date bindings")
replace_once(repository,
"""INSERT INTO projects (team_id, project_key, name, description, status, created_by, created_at, updated_at, version, archived_by) SELECT ?, ?, ?, ?, 'active', ?, ?, ?, 1, NULL""",
"""INSERT INTO projects (team_id, project_key, name, description, planned_start_date, planned_end_date, status, created_by, created_at, updated_at, version, archived_by) SELECT ?, ?, ?, ?, ?, ?, 'active', ?, ?, ?, 1, NULL""",
"project create SQL columns and placeholders")
replace_once(repository,
"""            .bind_refs([
                &team,
                &key,
                &name,
                &description,
                &actor,
                &now,""",
"""            .bind_refs([
                &team,
                &key,
                &name,
                &description,
                &planned_start,
                &planned_end,
                &actor,
                &now,""",
"project create SQL bind dates")
replace_once(repository,
"""json_object('team_id', team_id, 'project_key', project_key, 'initial_project_leader_id', ?)""",
"""json_object('team_id', team_id, 'project_key', project_key, 'initial_project_leader_id', ?, 'planned_start_date', planned_start_date, 'planned_end_date', planned_end_date)""",
"project create audit metadata")
replace_once(repository,
"""    async fn update_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(""",
"""    async fn update_project_atomic(
        &mut self,
        actor_id: i64,
        project_id: i64,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        planned_start_date: Option<&str>,
        planned_end_date: Option<&str>,
        now: i64,
    ) -> Result<(), OrganizationResourceRepositoryError> {
        let db = SendWrapper::new(""",
"project update repository signature")
replace_once(repository,
"""        let name = D1Type::Text(name);
        let description = optional_text(description);
        let update = db
            .prepare(
                "UPDATE projects SET name = ?, description = ?, updated_at = ?, version = version + 1""",
"""        let name = D1Type::Text(name);
        let description = optional_text(description);
        let planned_start = optional_text(planned_start_date);
        let planned_end = optional_text(planned_end_date);
        let update = db
            .prepare(
                "UPDATE projects SET name = ?, description = ?, planned_start_date = ?, planned_end_date = ?, updated_at = ?, version = version + 1""",
"project update SQL date parameters")
replace_once(repository,
""".bind_refs([&name, &description, &now, &project, &version, &actor])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'project.updated', 'project', ?, '更新项目信息', json_object('previous_version', ?, 'new_version', ?), ? WHERE changes() = 1",
            )
            .bind_refs([
                &actor,
                &project,
                &version,
                &new_version,
                &now,
            ])""",
""".bind_refs([
                &name,
                &description,
                &planned_start,
                &planned_end,
                &now,
                &project,
                &version,
                &actor,
            ])
            .map_err(|_| OrganizationResourceRepositoryError::Unavailable)?;
        let audit = db
            .prepare(
                "INSERT INTO audit_logs (actor_id, action, target_type, target_id, summary, metadata_json, created_at) SELECT ?, 'project.updated', 'project', ?, '更新项目信息', json_object('previous_version', ?, 'new_version', ?, 'planned_start_date', ?, 'planned_end_date', ?), ? WHERE changes() = 1",
            )
            .bind_refs([
                &actor,
                &project,
                &version,
                &new_version,
                &planned_start,
                &planned_end,
                &now,
            ])""",
"project update bind and audit metadata")

org_api = "crates/task-worker/src/organization_api.rs"
replace_once(org_api,
"""pub struct ProjectView {
    /// 项目 ID。
    pub id: i64,
    /// 所属团队 ID。
    pub team_id: i64,
    /// 项目唯一标识。
    pub project_key: String,
    /// 项目名称。
    pub name: String,
    /// 项目说明。
    pub description: Option<String>,
    /// 资源版本号，用于并发更新。""",
"""pub struct ProjectView {
    /// 项目 ID。
    pub id: i64,
    /// 所属团队 ID。
    pub team_id: i64,
    /// 项目唯一标识。
    pub project_key: String,
    /// 项目名称。
    pub name: String,
    /// 项目说明。
    pub description: Option<String>,
    /// 计划开始日期（YYYY-MM-DD）；未设置时为空。
    pub planned_start_date: Option<String>,
    /// 计划结束日期（YYYY-MM-DD）；未设置时为空。
    pub planned_end_date: Option<String>,
    /// 资源版本号，用于并发更新。""",
"project public view date fields")
replace_once(org_api,
"""struct ProjectRow {
    id: i64,
    team_id: i64,
    project_key: String,
    name: String,
    description: Option<String>,
    version: i64,""",
"""struct ProjectRow {
    id: i64,
    team_id: i64,
    project_key: String,
    name: String,
    description: Option<String>,
    planned_start_date: Option<String>,
    planned_end_date: Option<String>,
    version: i64,""",
"project row date fields")
replace_once(org_api,
"""            project_key: row.project_key,
            name: row.name,
            description: row.description,
            version: row.version,""",
"""            project_key: row.project_key,
            name: row.name,
            description: row.description,
            planned_start_date: row.planned_start_date,
            planned_end_date: row.planned_end_date,
            version: row.version,""",
"project row date mapping")

for query in [
    "crates/task-domain/queries/project_list.sql",
    "crates/task-domain/queries/project_list_archived_admin.sql",
]:
    replace_once(
        query,
        "SELECT p.id, p.team_id, p.project_key, p.name, p.description, p.version, p.status",
        "SELECT p.id, p.team_id, p.project_key, p.name, p.description, p.planned_start_date, p.planned_end_date, p.version, p.status",
        f"{query} projection",
    )

ui = "crates/task-worker/src/ui.rs"
replace_once(ui,
"""                                    <label class="task-form-field" id="project-resource-leader-field" hidden="hidden">""",
"""                                    <label class="task-form-field">
                                        <span>"计划开始日期"</span>
                                        <input id="project-resource-start-date" type="date">
                                    </label>
                                    <label class="task-form-field">
                                        <span>"计划结束日期"</span>
                                        <input id="project-resource-end-date" type="date">
                                    </label>
                                    <label class="task-form-field" id="project-resource-leader-field" hidden="hidden">""",
"project create date inputs")

js = "crates/task-worker/src/assets/tasks.js"
replace_once(js,
"function resourceEditorForm(name, description, onSave) {",
"function resourceEditorForm(name, description, onSave, schedule = null) {",
"resource editor optional schedule argument")
replace_once(js,
"""  descriptionLabel.append(descriptionCaption, descriptionInput);
  const save = document.createElement("button");""",
"""  descriptionLabel.append(descriptionCaption, descriptionInput);
  const scheduleFields = [];
  let plannedStartInput = null;
  let plannedEndInput = null;
  if (schedule) {
    const startLabel = document.createElement("label");
    startLabel.className = "task-form-field";
    const startCaption = document.createElement("span");
    startCaption.textContent = "计划开始日期";
    plannedStartInput = document.createElement("input");
    plannedStartInput.type = "date";
    plannedStartInput.value = schedule.plannedStartDate || "";
    startLabel.append(startCaption, plannedStartInput);

    const endLabel = document.createElement("label");
    endLabel.className = "task-form-field";
    const endCaption = document.createElement("span");
    endCaption.textContent = "计划结束日期";
    plannedEndInput = document.createElement("input");
    plannedEndInput.type = "date";
    plannedEndInput.value = schedule.plannedEndDate || "";
    endLabel.append(endCaption, plannedEndInput);
    scheduleFields.push(startLabel, endLabel);
  }
  const save = document.createElement("button");""",
"resource editor date fields")
replace_once(js,
"  form.append(nameLabel, descriptionLabel, save, status);",
"  form.append(nameLabel, descriptionLabel, ...scheduleFields, save, status);",
"resource editor append schedule fields")
replace_once(js,
"      await onSave(nameInput.value, descriptionInput.value);",
"""      const saveArguments = [nameInput.value, descriptionInput.value];
      if (schedule) {
        saveArguments.push(
          plannedStartInput.value || null,
          plannedEndInput.value || null,
        );
      }
      await onSave(...saveArguments);""",
"resource editor save date arguments")
replace_once(js,
"""  const projectResourceDescription = document.querySelector("#project-resource-description");""",
"""  const projectResourceDescription = document.querySelector("#project-resource-description");
  const projectResourceStartDate = document.querySelector("#project-resource-start-date");
  const projectResourceEndDate = document.querySelector("#project-resource-end-date");""",
"project date form element bindings")
replace_once(js,
"""            description: projectResourceDescription.value.trim() || null,
            initial_project_leader_id:""",
"""            description: projectResourceDescription.value.trim() || null,
            planned_start_date: projectResourceStartDate.value || null,
            planned_end_date: projectResourceEndDate.value || null,
            initial_project_leader_id:""",
"project create JSON date fields")
replace_once(js,
"""        card.append(resourceStatusNode(project.status));
        if (project.status === "active") {""",
"""        card.append(resourceStatusNode(project.status));
        if (project.planned_start_date || project.planned_end_date) {
          const plannedRange = document.createElement("p");
          plannedRange.className = "directory-hint";
          plannedRange.textContent = "计划周期：" +
            (project.planned_start_date || "未设置") + " 至 " +
            (project.planned_end_date || "未设置");
          card.append(plannedRange);
        }
        if (project.status === "active") {""",
"project planned date card display")
replace_once(js,
"""          const editor = resourceEditorForm(project.name, project.description, async (name, description) => {
            await patchDirectoryJson("/api/projects/" + encodeURIComponent(project.id), {
              expected_version: project.version,
              name: name.trim(),
              description: description.trim() || null,
            });
            await loadProjects();
          });""",
"""          const editor = resourceEditorForm(
            project.name,
            project.description,
            async (name, description, plannedStartDate, plannedEndDate) => {
              await patchDirectoryJson("/api/projects/" + encodeURIComponent(project.id), {
                expected_version: project.version,
                name: name.trim(),
                description: description.trim() || null,
                planned_start_date: plannedStartDate,
                planned_end_date: plannedEndDate,
              });
              await loadProjects();
            },
            {
              plannedStartDate: project.planned_start_date,
              plannedEndDate: project.planned_end_date,
            },
          );""",
"project edit JSON date fields")

migration_path = ROOT / "crates/task-worker/migrations/0015_project_planned_date_range.sql"
migration = """-- Optional date-only project planning window. Application validation enforces real Gregorian dates.
ALTER TABLE projects
ADD COLUMN planned_start_date TEXT
CHECK (
    planned_start_date IS NULL OR (
        length(planned_start_date) = 10
        AND planned_start_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
    )
);

ALTER TABLE projects
ADD COLUMN planned_end_date TEXT
CHECK (
    planned_end_date IS NULL OR (
        length(planned_end_date) = 10
        AND planned_end_date GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'
    )
);

CREATE TRIGGER projects_validate_planned_date_range_insert
BEFORE INSERT ON projects
WHEN NEW.planned_start_date IS NOT NULL
 AND NEW.planned_end_date IS NOT NULL
 AND NEW.planned_start_date > NEW.planned_end_date
BEGIN
    SELECT RAISE(ABORT, 'project planned start date must not be after planned end date');
END;

CREATE TRIGGER projects_validate_planned_date_range_update
BEFORE UPDATE OF planned_start_date, planned_end_date ON projects
WHEN NEW.planned_start_date IS NOT NULL
 AND NEW.planned_end_date IS NOT NULL
 AND NEW.planned_start_date > NEW.planned_end_date
BEGIN
    SELECT RAISE(ABORT, 'project planned start date must not be after planned end date');
END;
"""
if migration_path.exists():
    if migration_path.read_text(encoding="utf-8") != migration:
        raise RuntimeError("migration 0015 already exists with different content")
else:
    migration_path.write_text(migration, encoding="utf-8")

test = "crates/task-worker/scripts/test-organization-resource-lifecycle.py"
replace_once(test,
"if len(migration_files) != 15:",
"if len(migration_files) != 16:",
"organization migration count")
replace_once(test,
'raise AssertionError(f"Expected 15 D1 migration files, found {len(migration_files)}")',
'raise AssertionError(f"Expected 16 D1 migration files, found {len(migration_files)}")',
"organization migration count error message")
replace_once(test,
"\ndef main() -> None:\n",
"""
def test_project_planned_date_range(connection: sqlite3.Connection) -> None:
    seed_team(connection, 102, "project-date-range")
    seed_project(connection, 220, 102, "planned-window")
    connection.commit()

    assert_equal(
        scalar(connection, "SELECT planned_start_date FROM projects WHERE id = 220"),
        None,
        "Existing projects must receive a nullable planned start date",
    )
    assert_equal(
        scalar(connection, "SELECT planned_end_date FROM projects WHERE id = 220"),
        None,
        "Existing projects must receive a nullable planned end date",
    )

    connection.execute(
        """
        UPDATE projects
        SET planned_start_date = '2026-02-01', planned_end_date = '2026-02-28'
        WHERE id = 220
        """
    )
    assert_equal(
        tuple(connection.execute(
            "SELECT planned_start_date, planned_end_date FROM projects WHERE id = 220"
        ).fetchone()),
        ("2026-02-01", "2026-02-28"),
        "A valid inclusive planning window must persist",
    )
    connection.execute("UPDATE projects SET planned_end_date = NULL WHERE id = 220")
    assert_equal(
        scalar(connection, "SELECT planned_end_date FROM projects WHERE id = 220"),
        None,
        "Each side of the planning window may be independently unset",
    )
    connection.execute(
        "UPDATE projects SET planned_start_date = NULL, planned_end_date = '2026-03-01' WHERE id = 220"
    )
    assert_equal(
        scalar(connection, "SELECT planned_end_date FROM projects WHERE id = 220"),
        "2026-03-01",
        "An end date may be set without a start date",
    )

    must_fail(
        connection,
        "UPDATE projects SET planned_start_date = '2026-03-02', planned_end_date = '2026-03-01' WHERE id = 220",
    )
    must_fail(
        connection,
        "UPDATE projects SET planned_start_date = '2026/03/01' WHERE id = 220",
    )
    must_fail(
        connection,
        """
        INSERT INTO projects (
            id, team_id, project_key, name, status, created_by, created_at, updated_at,
            planned_start_date, planned_end_date
        ) VALUES (221, 102, 'bad-date-shape', 'bad-date-shape', 'active', 1, 100, 100,
                  '2026-03-01', '2026-02-28')
        """,
    )

    # The date-only plan is resource metadata and survives archive/restore unchanged.
    connection.execute(
        "UPDATE projects SET planned_start_date = '2026-03-01', planned_end_date = '2026-03-31' WHERE id = 220"
    )
    connection.execute(
        "UPDATE projects SET status = 'archived', version = version + 1 WHERE id = 220"
    )
    connection.execute(
        "UPDATE projects SET status = 'active', version = version + 1 WHERE id = 220"
    )
    assert_equal(
        tuple(connection.execute(
            "SELECT planned_start_date, planned_end_date FROM projects WHERE id = 220"
        ).fetchone()),
        ("2026-03-01", "2026-03-31"),
        "Project planned date range must survive archive and restore",
    )


def main() -> None:
""",
"project planned date range SQLite regression")
replace_once(test,
"    test_team_restore_batch_guards(connection)\n    connection.close()",
"    test_team_restore_batch_guards(connection)\n    test_project_planned_date_range(connection)\n    connection.close()",
"invoke project planned date range regression")

smoke = "crates/task-worker/scripts/ui-smoke.sh"
replace_once(smoke,
'''grep -Fq 'id="project-resource-create-form"' "$state_dir/projects.html"
grep -Fq 'id="project-resource-status"' "$state_dir/projects.html"''',
'''grep -Fq 'id="project-resource-create-form"' "$state_dir/projects.html"
grep -Fq 'id="project-resource-status"' "$state_dir/projects.html"
grep -Fq 'id="project-resource-start-date"' "$state_dir/projects.html"
grep -Fq 'id="project-resource-end-date"' "$state_dir/projects.html"
grep -Fq 'planned_start_date:' "$state_dir/js"
grep -Fq 'planned_end_date:' "$state_dir/js"
grep -Fq 'project.planned_start_date' "$state_dir/js"
grep -Fq 'project.planned_end_date' "$state_dir/js"''',
"project schedule UI SSR smoke assertions")

print("Patched project planning dates across application service, D1, API, UI, migration and regression tests.")
