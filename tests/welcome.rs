use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    let page = app.get("/").await.assert_ok().assert_inertia();
    assert_eq!(page.page().component, "Home");
    page.has("featured_banners")
        .has("recommended_events")
        .has("free_events")
        .has("categories.5")
        .has("campuses.4")
        .has("total_published_events");
}
