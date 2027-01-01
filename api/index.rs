use decisionstamp::{gemini::Gemini, web};
use tower::ServiceBuilder;
use vercel_runtime::{Error, axum::VercelLayer};

#[tokio::main]
async fn main() -> Result<(), Error> {
    let app = ServiceBuilder::new()
        .layer(VercelLayer::new())
        .service(web::router(Gemini::from_env()));
    vercel_runtime::run(app).await
}
