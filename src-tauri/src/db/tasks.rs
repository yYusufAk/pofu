#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::domain::{Difficulty, NewTask, TaskStatus};
    use crate::error::AppError;

    const NOW: i64 = 1_764_000_000;

    fn new(title: &str) -> NewTask {
        NewTask { title: title.into(), difficulty: Difficulty::Medium, due_at: None }
    }

    #[test]
    fn create_trims_and_lists() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, NewTask { title: "  Rapor yaz ".into(), difficulty: Difficulty::Hard, due_at: Some(NOW + 3600) }, NOW).unwrap();
        assert_eq!(t.title, "Rapor yaz");
        assert_eq!(t.status, TaskStatus::Open);
        assert_eq!(t.snooze_count, 0);
        assert_eq!(t.difficulty, Difficulty::Hard);
        assert_eq!(t.due_at, Some(NOW + 3600));
        assert_eq!(list_visible(&c, NOW - 100).unwrap().len(), 1);
    }

    #[test]
    fn rejects_blank_title() {
        let c = db::open_in_memory().unwrap();
        assert!(matches!(create(&c, new("   "), NOW), Err(AppError::Validation(_))));
    }

    #[test]
    fn caps_title_at_300_chars() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new(&"ğ".repeat(500)), NOW).unwrap();
        assert_eq!(t.title.chars().count(), 300);
    }

    #[test]
    fn complete_then_visible_today_only() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Su iç"), NOW).unwrap();
        let done = complete(&c, &t.id, NOW).unwrap();
        assert_eq!(done.status, TaskStatus::Done);
        assert_eq!(done.completed_at, Some(NOW));
        assert_eq!(list_visible(&c, NOW - 100).unwrap().len(), 1);
        assert!(list_visible(&c, NOW + 100).unwrap().is_empty());
        assert!(list_open(&c).unwrap().is_empty());
        let back = reopen(&c, &t.id, NOW + 5).unwrap();
        assert_eq!(back.status, TaskStatus::Open);
        assert_eq!(back.completed_at, None);
    }

    #[test]
    fn soft_delete_hides() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Sil beni"), NOW).unwrap();
        soft_delete(&c, &t.id, NOW).unwrap();
        assert!(list_visible(&c, NOW - 100).unwrap().is_empty());
        assert!(list_open(&c).unwrap().is_empty());
        assert!(matches!(get(&c, &t.id), Err(AppError::NotFound(_))));
    }

    #[test]
    fn snooze_increments_and_sets_until() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Ertele"), NOW).unwrap();
        snooze(&c, &t.id, NOW + 600, NOW).unwrap();
        let s = snooze(&c, &t.id, NOW + 600, NOW).unwrap();
        assert_eq!(s.snooze_count, 2);
        assert_eq!(s.snoozed_until, Some(NOW + 600));
    }

    #[test]
    fn mark_started_and_first_step() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, new("Tez"), NOW).unwrap();
        assert_eq!(mark_started(&c, &t.id, NOW).unwrap().started_at, Some(NOW));
        assert_eq!(set_first_step(&c, &t.id, " Dosyayı aç ", NOW).unwrap().first_step.as_deref(), Some("Dosyayı aç"));
    }

    #[test]
    fn update_patch_changes_and_clears_fields() {
        let c = db::open_in_memory().unwrap();
        let t = create(&c, NewTask { title: "A".into(), difficulty: Difficulty::Easy, due_at: Some(NOW) }, NOW).unwrap();
        let u = update(&c, &t.id, crate::domain::TaskPatch { title: Some("B".into()), due_at: Some(None), ..Default::default() }, NOW + 1).unwrap();
        assert_eq!(u.title, "B");
        assert_eq!(u.due_at, None);
        assert_eq!(u.difficulty, Difficulty::Easy);
        assert_eq!(u.updated_at, NOW + 1);
    }

    #[test]
    fn missing_task_returns_not_found() {
        let c = db::open_in_memory().unwrap();
        assert!(matches!(complete(&c, "yok", NOW), Err(AppError::NotFound(_))));
    }
}
