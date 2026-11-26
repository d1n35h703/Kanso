use personal_desktop_hub_lib::db::websites::{
    create_category, create_website, delete_website, get_website, list_websites, update_website,
    CreateWebsiteInput, UpdateWebsiteInput, WebsiteFilter,
};
use personal_desktop_hub_lib::db::DbManager;
use tempfile::NamedTempFile;

#[test]
fn test_phase3_step6_end_to_end_verification() {
    let temp_file = NamedTempFile::new().expect("Failed to create temporary SQLite database");
    let db_path = temp_file.path().to_path_buf();

    let created_site_id: String;
    let category_id: String;

    // STEP 6.1: Adding a website persists through Rust and SQLite
    {
        let mut db =
            DbManager::new(&db_path).expect("Failed to initialize DbManager for Session 1");

        let cat = create_category(db.connection_mut(), "Productivity Tools", Some("zap"))
            .expect("Failed to create custom category");
        category_id = cat.id;

        let input = CreateWebsiteInput {
            url: "https://news.ycombinator.com/item?id=123".to_string(),
            title: "Hacker News Discussion".to_string(),
            description: Some("Tech aggregator news discussion thread".to_string()),
            category_id: Some(category_id.clone()),
            is_favorite: Some(true),
            notes: Some("Read community discussion regarding systems programming".to_string()),
            tags: Some(vec![
                "news".to_string(),
                "tech".to_string(),
                "systems".to_string(),
            ]),
        };

        let site = create_website(db.connection_mut(), input)
            .expect("Adding website should persist to SQLite");
        created_site_id = site.id.clone();

        assert_eq!(site.title, "Hacker News Discussion");
        assert_eq!(
            site.normalized_url,
            "https://news.ycombinator.com/item?id=123"
        );
        assert!(site.is_favorite);
        assert_eq!(site.tags, vec!["news", "systems", "tech"]);
    } // Session 1 terminates; database connection closed

    // STEP 6.5 (First check): Records remain available after restarting application
    {
        let db = DbManager::new(&db_path).expect("Failed to reopen DbManager for Session 2");
        let site = get_website(db.connection(), &created_site_id)
            .expect("Query failed")
            .expect("Website must survive restart");

        assert_eq!(site.title, "Hacker News Discussion");
        assert_eq!(site.category_name, Some("Productivity Tools".to_string()));
        assert_eq!(site.tags, vec!["news", "systems", "tech"]);
    }

    // STEP 6.2: Editing a website persists correctly
    {
        let mut db = DbManager::new(&db_path).expect("Failed to reopen DbManager for Session 3");

        let update_input = UpdateWebsiteInput {
            id: created_site_id.clone(),
            url: None,
            title: Some("Hacker News - High Quality Thread".to_string()),
            description: Some("Updated description with community takeaways".to_string()),
            category_id: Some(category_id.clone()),
            is_favorite: Some(false),
            is_archived: Some(false),
            notes: Some("Follow up on references next week".to_string()),
            tags: Some(vec!["news".to_string(), "systems".to_string()]),
        };

        let updated = update_website(db.connection_mut(), update_input)
            .expect("Editing website must persist to SQLite");

        assert_eq!(updated.title, "Hacker News - High Quality Thread");
        assert_eq!(
            updated.description,
            Some("Updated description with community takeaways".to_string())
        );
        assert!(!updated.is_favorite);
        assert_eq!(updated.tags, vec!["news", "systems"]);
        assert_eq!(
            updated.notes,
            Some("Follow up on references next week".to_string())
        );
    }

    // STEP 6.3: Duplicate URLs are rejected
    {
        let mut db = DbManager::new(&db_path).expect("Failed to reopen DbManager for Session 4");

        let duplicate_input = CreateWebsiteInput {
            url: "https://news.ycombinator.com/item?id=123#reply-box".to_string(), // normalizes to exact same canonical URL
            title: "Duplicate Hacker News Item".to_string(),
            description: None,
            category_id: None,
            is_favorite: None,
            notes: None,
            tags: None,
        };

        let err = create_website(db.connection_mut(), duplicate_input)
            .expect_err("Duplicate normalized URL must be rejected");

        match err {
            personal_desktop_hub_lib::error::AppError::DuplicateUrl(msg) => {
                assert!(msg.contains("A bookmark with this URL already exists"));
                assert!(msg.contains(&created_site_id));
            }
            other => panic!("Expected DuplicateUrl error, got {:?}", other),
        }
    }

    // STEP 6.4: Deleting a website creates the expected tombstone
    {
        let mut db = DbManager::new(&db_path).expect("Failed to reopen DbManager for Session 5");

        let deleted = delete_website(db.connection_mut(), &created_site_id)
            .expect("Deleting website must succeed");
        assert!(deleted);

        // Verify website no longer returned in list
        let list = list_websites(db.connection(), WebsiteFilter::default())
            .expect("Failed to list websites");
        assert_eq!(list.len(), 0);

        // Verify tombstone exists in deletion_tombstones table
        let (entity_id, entity_type): (String, String) = db
            .connection()
            .query_row(
                "SELECT entity_id, entity_type FROM deletion_tombstones WHERE entity_id = ?1",
                [&created_site_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("Tombstone must be recorded in deletion_tombstones");

        assert_eq!(entity_id, created_site_id);
        assert_eq!(entity_type, "website");

        // Verify cascading deletion cleaned up website_tags
        let tag_junction_count: i64 = db
            .connection()
            .query_row(
                "SELECT count(*) FROM website_tags WHERE website_id = ?1",
                [&created_site_id],
                |row| row.get(0),
            )
            .expect("Junction count failed");
        assert_eq!(
            tag_junction_count, 0,
            "Cascading delete must clean up website_tags"
        );
    }

    // STEP 6.5 (Final check): Application restart preserves tombstone and category
    {
        let db = DbManager::new(&db_path).expect("Failed to reopen DbManager for Session 6");

        let tombstone_count: i64 = db
            .connection()
            .query_row(
                "SELECT count(*) FROM deletion_tombstones WHERE entity_id = ?1",
                [&created_site_id],
                |row| row.get(0),
            )
            .expect("Tombstone check failed");
        assert_eq!(
            tombstone_count, 1,
            "Tombstone must survive application restart"
        );

        let category_count: i64 = db
            .connection()
            .query_row(
                "SELECT count(*) FROM website_categories WHERE id = ?1",
                [&category_id],
                |row| row.get(0),
            )
            .expect("Category check failed");
        assert_eq!(
            category_count, 1,
            "Custom category must survive application restart"
        );
    }
}
