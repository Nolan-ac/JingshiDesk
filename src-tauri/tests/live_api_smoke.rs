use jingshi_client_lib::api::{ApiError, JingshiApi};
use jingshi_client_lib::models::ProductQuery;

#[tokio::test]
#[ignore = "hits live public jingshibang.com read-only catalog endpoints"]
async fn live_public_catalog_and_compliance_smoke() {
    let api = JingshiApi::new().expect("client builds");

    let (ok, latency) = api.ping_latency().await;
    assert!(ok, "jingshibang.com searchConfig should be reachable");
    println!("Live ping OK in {latency} ms");

    let filters = api.fetch_filter_options(None).await.expect("filters load");
    assert!(!filters.districts.is_empty(), "districts should not be empty");
    assert!(!filters.grades.is_empty(), "grades should not be empty");
    assert!(!filters.subjects.is_empty(), "subjects should not be empty");
    println!(
        "Filters OK: city={}, districts={}, grades={}, subjects={}, types={}",
        filters.city_name,
        filters.districts.len(),
        filters.grades.len(),
        filters.subjects.len(),
        filters.exam_types.len()
    );

    let query = ProductQuery {
        page: 1,
        limit: 5,
        store_grade: "高一".into(),
        store_subject: "数学".into(),
        include_assembly: true,
        source_mode: "paper".into(),
        ..Default::default()
    };
    let page = api.list_products(&query, None).await.expect("products load");
    assert!(!page.items.is_empty(), "should return live high-school math papers");
    assert!(page.total > 0, "total count should be positive");
    println!("Products OK: {} items returned, total={}", page.items.len(), page.total);

    let first = &page.items[0];
    let detail = api
        .get_product_detail(first.id, None)
        .await
        .expect("detail loads");
    assert_eq!(detail.id, first.id);
    assert!(!detail.store_name.is_empty());
    println!(
        "Detail OK: #{} '{}' price={} entitlement={:?}",
        detail.id, detail.store_name, detail.price, detail.entitlement
    );

    // Compliance verification: downloading without auth MUST be refused.
    let tmp = tempfile::tempdir().unwrap();
    let unauth_res = api
        .download_entitled_paper(first.id, "auto", tmp.path(), "", |_, _| {})
        .await;
    assert!(
        matches!(unauth_res, Err(ApiError::AuthRequired)),
        "unauthenticated download must be refused"
    );
    println!("Compliance check OK: unauthenticated download refused.");
}
