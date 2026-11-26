use personal_desktop_hub_lib::db::websites::{
    create_category, create_website, delete_website, get_website, list_categories, list_tags,
    list_websites, update_website, validate_and_normalize_url, CreateWebsiteInput,
    UpdateWebsiteInput, WebsiteFilter,
};
use personal_desktop_hub_lib::db::DbManager;
use tempfile::NamedTempFile;

#[test]
fn test_url_validation_and_normalization() {
    // Valid URLs
    let (raw, norm) = validate_and_normalize_url("https://example.com/docs#intro")
        .expect("Valid HTTPS URL should succeed");
    assert_eq!(raw, "https://example.com/docs#intro");
    assert_eq!(norm, "https://example.com/docs");

    let (_, norm_http) = validate_and_normalize_url("  http://archlinux.org/  ")
        .expect("Whitespace should be trimmed");
    assert_eq!(norm_http, "http://archlinux.org/");

    // Invalid URLs
    assert!(
        validate_and_normalize_url("").is_err(),
        "Empty URL must fail"
    );
    assert!(
        validate_and_normalize_url("javascript:alert(1)").is_err(),
        "Javascript protocol must be rejected"
    );
    assert!(
        validate_and_normalize_url("file:///etc/passwd").is_err(),
        "File protocol must be rejected"
    );
    assert!(
        validate_and_normalize_url("ftp://ftp.example.com").is_err(),
        "FTP protocol must be rejected"
    );
    assert!(
        validate_and_normalize_url("not a url at all").is_err(),
        "Invalid syntax must be rejected"
    );
}

#[test]
fn test_website_crud_lifecycle_and_tombstones() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let mut db = DbManager::new(temp_file.path()).expect("Failed to init DbManager");

    // 1. Verify default categories are seeded by V2 migration
    let categories = list_categories(db.connection()).expect("Failed to list categories");
    assert!(
        categories.len() >= 6,
        "V2 migration must pre-seed default categories"
    );

    // 2. Create custom category
    let custom_cat = create_category(db.connection_mut(), "Rust Ecosystem", Some("cpu"))
        .expect("Failed to create custom category");
    assert!(custom_cat.is_custom);
    assert_eq!(custom_cat.name, "Rust Ecosystem");

    // 3. Create website
    let input = CreateWebsiteInput {
        url: "https://doc.rust-lang.org/book/".to_string(),
        title: "The Rust Programming Language".to_string(),
        description: Some("Official guide to learning Rust".to_string()),
        category_id: Some(custom_cat.id.clone()),
        is_favorite: Some(true),
        notes: Some("Excellent reference for lifetimes and concurrency".to_string()),
        tags: Some(vec![
            "rust".to_string(),
            "docs".to_string(),
            "systems".to_string(),
        ]),
    };

    let site = create_website(db.connection_mut(), input).expect("Failed to create website");
    assert_eq!(site.title, "The Rust Programming Language");
    assert_eq!(site.normalized_url, "https://doc.rust-lang.org/book/");
    assert!(site.is_favorite);
    assert_eq!(site.category_name, Some("Rust Ecosystem".to_string()));
    assert_eq!(site.tags.len(), 3);

    // 4. Duplicate URL prevention test
    let dup_input = CreateWebsiteInput {
        url: "https://doc.rust-lang.org/book/#chapter-1".to_string(), // normalizes to same URL
        title: "Duplicate Rust Book".to_string(),
        description: None,
        category_id: None,
        is_favorite: None,
        notes: None,
        tags: None,
    };
    let dup_res = create_website(db.connection_mut(), dup_input);
    assert!(
        dup_res.is_err(),
        "Duplicate normalized URL must be rejected"
    );

    // 5. Query website by ID
    let fetched = get_website(db.connection(), &site.id)
        .expect("Failed to query website")
        .expect("Website must exist");
    assert_eq!(fetched.title, "The Rust Programming Language");
    assert_eq!(fetched.tags, vec!["docs", "rust", "systems"]); // ordered asc

    // 6. Update website
    let update_input = UpdateWebsiteInput {
        id: site.id.clone(),
        url: None,
        title: Some("The Rust Book (2nd Edition)".to_string()),
        description: Some("Updated edition".to_string()),
        category_id: None,
        is_favorite: Some(true),
        is_archived: Some(false),
        notes: Some("Updated note about async Rust".to_string()),
        tags: Some(vec!["rust".to_string(), "programming".to_string()]),
    };
    let updated =
        update_website(db.connection_mut(), update_input).expect("Failed to update website");
    assert_eq!(updated.title, "The Rust Book (2nd Edition)");
    assert_eq!(updated.tags, vec!["programming", "rust"]);
    assert_eq!(
        updated.notes,
        Some("Updated note about async Rust".to_string())
    );

    // 7. Filter and search
    // By query
    let search_res = list_websites(
        db.connection(),
        WebsiteFilter {
            query: Some("Edition".to_string()),
            ..Default::default()
        },
    )
    .expect("Failed to search websites");
    assert_eq!(search_res.len(), 1);

    // By tag
    let tag_res = list_websites(
        db.connection(),
        WebsiteFilter {
            tag: Some("rust".to_string()),
            ..Default::default()
        },
    )
    .expect("Failed to filter by tag");
    assert_eq!(tag_res.len(), 1);

    // By category
    let cat_res = list_websites(
        db.connection(),
        WebsiteFilter {
            category_id: Some(custom_cat.id.clone()),
            ..Default::default()
        },
    )
    .expect("Failed to filter by category");
    assert_eq!(cat_res.len(), 1);

    // 8. Delete website and verify deletion tombstone
    let deleted = delete_website(db.connection_mut(), &site.id).expect("Failed to delete website");
    assert!(deleted);

    let check_deleted = get_website(db.connection(), &site.id).expect("Query failed");
    assert!(check_deleted.is_none(), "Website must no longer exist");

    // Verify tombstone was generated
    let tombstone_count: i64 = db
        .connection()
        .query_row(
            "SELECT count(*) FROM deletion_tombstones WHERE entity_id = ?1 AND entity_type = 'website'",
            [&site.id],
            |row| row.get(0),
        )
        .expect("Tombstone query failed");
    assert_eq!(tombstone_count, 1, "Deletion tombstone must be recorded");

    // 9. Verify tags table still functional
    let tags = list_tags(db.connection()).expect("Failed to list tags");
    assert!(tags.len() >= 2);
}

#[test]
fn test_website_persistence_across_restarts() {
    let temp_file = NamedTempFile::new().expect("Failed to create temp db");
    let db_path = temp_file.path().to_path_buf();

    let site_id;
    // Session 1: Create category and website
    {
        let mut db = DbManager::new(&db_path).expect("Failed to init DbManager session 1");
        let custom_cat = create_category(db.connection_mut(), "Linux Kernel", Some("terminal"))
            .expect("Failed to create category");

        let input = CreateWebsiteInput {
            url: "https://kernel.org".to_string(),
            title: "The Linux Kernel Archives".to_string(),
            description: Some("Official Linux kernel repository".to_string()),
            category_id: Some(custom_cat.id.clone()),
            is_favorite: Some(true),
            notes: Some("Essential source for upstream Linux".to_string()),
            tags: Some(vec![
                "linux".to_string(),
                "kernel".to_string(),
                "os".to_string(),
            ]),
        };

        let site = create_website(db.connection_mut(), input).expect("Failed to create website");
        site_id = site.id;
        assert_eq!(site.normalized_url, "https://kernel.org/");
    } // db dropped / connection closed

    // Session 2: Reopen same database file, verify all records persist
    {
        let db = DbManager::new(&db_path).expect("Failed to reopen DbManager session 2");
        let loaded_site = get_website(db.connection(), &site_id)
            .expect("Query failed")
            .expect("Website must persist across restart");

        assert_eq!(loaded_site.title, "The Linux Kernel Archives");
        assert_eq!(loaded_site.category_name, Some("Linux Kernel".to_string()));
        assert!(loaded_site.is_favorite);
        assert_eq!(loaded_site.tags, vec!["kernel", "linux", "os"]);
        assert_eq!(
            loaded_site.notes,
            Some("Essential source for upstream Linux".to_string())
        );
    }
}
