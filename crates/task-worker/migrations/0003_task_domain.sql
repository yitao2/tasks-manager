-- TeamWork task/project domain schema.
-- Prerequisites: users(id), teams(id), projects(id) are created by the account/organization migrations.

CREATE TABLE tasks (
    id INTEGER PRIMARY KEY,
    task_no TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL CHECK (length(trim(title)) > 0),
    description TEXT,
    team_id INTEGER NOT NULL REFERENCES teams(id),
    project_id INTEGER REFERENCES projects(id),
    creator_id INTEGER NOT NULL REFERENCES users(id),
    assignee_id INTEGER NOT NULL REFERENCES users(id),
    source TEXT NOT NULL CHECK (source IN ('manager_assigned', 'self_created')),
    status TEXT NOT NULL DEFAULT 'todo'
        CHECK (status IN ('todo', 'in_progress', 'blocked', 'review', 'done', 'cancelled')),
    priority TEXT NOT NULL DEFAULT 'normal'
        CHECK (priority IN ('urgent', 'high', 'normal', 'low')),
    progress INTEGER NOT NULL DEFAULT 0 CHECK (progress BETWEEN 0 AND 100),
    start_date TEXT,
    due_date TEXT,
    original_due_date TEXT,
    estimate_minutes INTEGER CHECK (estimate_minutes IS NULL OR estimate_minutes > 0),
    requires_review INTEGER NOT NULL DEFAULT 0 CHECK (requires_review IN (0, 1)),
    started_at INTEGER,
    completed_at INTEGER,
    version INTEGER NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    archived_at INTEGER,
    CHECK (status != 'done' OR progress = 100),
    CHECK (status != 'todo' OR progress = 0),
    CHECK (source != 'self_created' OR creator_id = assignee_id),
    CHECK (project_id IS NULL OR project_id > 0),
    CHECK (start_date IS NULL OR due_date IS NULL OR start_date <= due_date)
);

CREATE INDEX idx_tasks_assignee_status_due
    ON tasks(assignee_id, status, due_date);
CREATE INDEX idx_tasks_team_status_due
    ON tasks(team_id, status, due_date);
CREATE INDEX idx_tasks_team_updated_id
    ON tasks(team_id, updated_at DESC, id DESC);
CREATE INDEX idx_tasks_team_project
    ON tasks(team_id, project_id, updated_at DESC, id DESC);
CREATE INDEX idx_tasks_team_assignee_status
    ON tasks(team_id, assignee_id, status);
CREATE INDEX idx_tasks_project_status
    ON tasks(project_id, status);
CREATE INDEX idx_tasks_creator_created
    ON tasks(creator_id, created_at);

CREATE TABLE task_collaborators (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    user_id INTEGER NOT NULL REFERENCES users(id),
    role TEXT NOT NULL DEFAULT 'collaborator'
        CHECK (role IN ('collaborator', 'observer')),
    created_at INTEGER NOT NULL,
    UNIQUE(task_id, user_id)
);

CREATE INDEX idx_task_collaborators_user
    ON task_collaborators(user_id, task_id);

CREATE TABLE task_updates (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    author_id INTEGER NOT NULL REFERENCES users(id),
    progress_before INTEGER NOT NULL CHECK (progress_before BETWEEN 0 AND 100),
    progress_after INTEGER NOT NULL CHECK (progress_after BETWEEN 0 AND 100),
    content TEXT NOT NULL CHECK (length(trim(content)) > 0),
    blocker TEXT,
    next_step TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX idx_task_updates_task_created
    ON task_updates(task_id, created_at);
CREATE INDEX idx_task_updates_task_created_id
    ON task_updates(task_id, created_at DESC, id DESC);

CREATE TABLE task_events (
    id INTEGER PRIMARY KEY,
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    actor_id INTEGER NOT NULL REFERENCES users(id),
    event_type TEXT NOT NULL CHECK (
        event_type IN (
            'task.created',
            'task.assigned',
            'task.status_changed',
            'task.progress_updated',
            'task.due_date_changed',
            'task.completed_first',
            'task.completed_again',
            'task.reopened',
            'task.blocked',
            'task.unblocked',
            'task.archived',
            'task.cancelled'
        )
    ),
    field_name TEXT,
    old_value TEXT,
    new_value TEXT,
    reason TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX idx_task_events_task_created
    ON task_events(task_id, created_at);
CREATE INDEX idx_task_events_task_created_id
    ON task_events(task_id, created_at DESC, id DESC);

CREATE UNIQUE INDEX idx_task_events_first_completion
    ON task_events(task_id)
    WHERE event_type = 'task.completed_first';

CREATE TABLE notifications (
    id INTEGER PRIMARY KEY,
    recipient_id INTEGER NOT NULL REFERENCES users(id),
    actor_id INTEGER NOT NULL REFERENCES users(id),
    task_id INTEGER NOT NULL REFERENCES tasks(id),
    event_id INTEGER NOT NULL REFERENCES task_events(id),
    notification_type TEXT NOT NULL CHECK (
        notification_type IN (
            'task_assigned',
            'task_progress_updated',
            'task_blocked',
            'task_review_requested',
            'task_review_returned',
            'task_completed',
            'task_due_date_changed',
            'task_reopened'
        )
    ),
    read_at INTEGER,
    created_at INTEGER NOT NULL,
    UNIQUE(event_id, recipient_id)
);

CREATE INDEX idx_notifications_recipient_read_created
    ON notifications(recipient_id, read_at, created_at DESC);
CREATE INDEX idx_notifications_recipient_created
    ON notifications(recipient_id, created_at DESC, id DESC);
CREATE INDEX idx_notifications_task_created
    ON notifications(task_id, created_at);

CREATE TRIGGER task_events_no_update
BEFORE UPDATE ON task_events
BEGIN
    SELECT RAISE(ABORT, 'task_events are append-only');
END;

CREATE TRIGGER task_events_no_delete
BEFORE DELETE ON task_events
BEGIN
    SELECT RAISE(ABORT, 'task_events are append-only');
END;

CREATE TRIGGER task_updates_no_update
BEFORE UPDATE ON task_updates
BEGIN
    SELECT RAISE(ABORT, 'task_updates are append-only');
END;

CREATE TRIGGER task_updates_no_delete
BEFORE DELETE ON task_updates
BEGIN
    SELECT RAISE(ABORT, 'task_updates are append-only');
END;


-- Defense in depth: task assignment and project ownership must remain valid
-- even if a future application path bypasses the current authorization service.
CREATE TRIGGER tasks_validate_scope_insert
BEFORE INSERT ON tasks
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1 FROM teams
            WHERE id = NEW.team_id AND status = 'active'
        ) THEN RAISE(ABORT, 'task requires an active team')
    END;
    SELECT CASE
        WHEN NEW.project_id IS NOT NULL
         AND NOT EXISTS (
            SELECT 1 FROM projects
            WHERE id = NEW.project_id
              AND team_id = NEW.team_id
              AND status = 'active'
         ) THEN RAISE(ABORT, 'task project must belong to its active team')
    END;
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1
            FROM users u
            INNER JOIN team_members tm
                ON tm.user_id = u.id
               AND tm.team_id = NEW.team_id
               AND tm.status = 'active'
            WHERE u.id = NEW.assignee_id
              AND u.status = 'active'
        ) THEN RAISE(ABORT, 'task assignee must be an active team member')
    END;
    SELECT CASE
        WHEN NEW.project_id IS NOT NULL
         AND NOT EXISTS (
            SELECT 1
            FROM project_members pm
            INNER JOIN projects p
                ON p.id = pm.project_id
               AND p.team_id = NEW.team_id
               AND p.status = 'active'
            WHERE pm.project_id = NEW.project_id
              AND pm.user_id = NEW.assignee_id
              AND pm.status = 'active'
         ) THEN RAISE(ABORT, 'task assignee must be an active project member')
    END;
END;

CREATE TRIGGER tasks_validate_scope_update
BEFORE UPDATE OF team_id, project_id, assignee_id ON tasks
BEGIN
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1 FROM teams
            WHERE id = NEW.team_id AND status = 'active'
        ) THEN RAISE(ABORT, 'task requires an active team')
    END;
    SELECT CASE
        WHEN NEW.project_id IS NOT NULL
         AND NOT EXISTS (
            SELECT 1 FROM projects
            WHERE id = NEW.project_id
              AND team_id = NEW.team_id
              AND status = 'active'
         ) THEN RAISE(ABORT, 'task project must belong to its active team')
    END;
    SELECT CASE
        WHEN NOT EXISTS (
            SELECT 1
            FROM users u
            INNER JOIN team_members tm
                ON tm.user_id = u.id
               AND tm.team_id = NEW.team_id
               AND tm.status = 'active'
            WHERE u.id = NEW.assignee_id
              AND u.status = 'active'
        ) THEN RAISE(ABORT, 'task assignee must be an active team member')
    END;
    SELECT CASE
        WHEN NEW.project_id IS NOT NULL
         AND NOT EXISTS (
            SELECT 1
            FROM project_members pm
            INNER JOIN projects p
                ON p.id = pm.project_id
               AND p.team_id = NEW.team_id
               AND p.status = 'active'
            WHERE pm.project_id = NEW.project_id
              AND pm.user_id = NEW.assignee_id
              AND pm.status = 'active'
         ) THEN RAISE(ABORT, 'task assignee must be an active project member')
    END;
END;
