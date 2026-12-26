-- Keep only lifecycle events used by time-window metrics and trend aggregation.
-- This avoids reading every progress/update event when a report needs create/complete counts.
CREATE INDEX idx_task_events_analytics_event_range
    ON task_events(created_at, task_id, event_type)
    WHERE event_type IN (
        'task.created',
        'task.completed_first',
        'task.completed_again'
    );
