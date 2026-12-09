use laravel::testing::prelude::*;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    let page = app.get("/").await.assert_ok().assert_inertia();
    assert_eq!(page.page().component, "Events/Index");
}
