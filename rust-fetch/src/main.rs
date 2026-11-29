use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::net::TcpListener;

const POST_1_URL: &str = "https://jsonplaceholder.typicode.com/posts/1";
const POST_2_URL: &str = "https://jsonplaceholder.typicode.com/posts/2";
const DEFAULT_PORT: &str = "8081";

#[derive(Clone)]
struct AppState {
    client: reqwest::Client,
    data_path: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct Post {
    #[serde(rename = "userId")]
    user_id: u64,
    id: u64,
    title: String,
    body: String,
}

#[derive(Serialize)]
struct FetchResponse {
    message: String,
    file: String,
    posts: Vec<Post>,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

struct AppError {
    status: StatusCode,
    message: String,
}

impl AppError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}

/// Resolves the shared JSON file path whether run from `hybrid-assignment/` or `rust-fetch/`.
fn resolve_data_path() -> PathBuf {
    if let Ok(custom_path) = env::var("DATA_FILE") {
        if !custom_path.trim().is_empty() {
            return PathBuf::from(custom_path);
        }
    }

    if let Ok(cwd) = env::current_dir() {
        if cwd.file_name().and_then(|n| n.to_str()) == Some("rust-fetch") {
            return PathBuf::from("../data/posts.json");
        }
    }

    PathBuf::from("data/posts.json")
}

async fn fetch_post(client: &reqwest::Client, url: &str) -> Result<Post, AppError> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|err| {
            AppError::new(
                StatusCode::BAD_GATEWAY,
                format!("Failed to reach upstream API ({url}): {err}"),
            )
        })?
        .error_for_status()
        .map_err(|err| {
            AppError::new(
                StatusCode::BAD_GATEWAY,
                format!("Upstream API returned an error ({url}): {err}"),
            )
        })?;

    response.json::<Post>().await.map_err(|err| {
        AppError::new(
            StatusCode::BAD_GATEWAY,
            format!("Failed to parse JSON from upstream API ({url}): {err}"),
        )
    })
}

async fn write_posts_atomically(path: &Path, json_bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await.map_err(|err| {
                AppError::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!(
                        "Failed to create data directory '{}': {err}",
                        parent.display()
                    ),
                )
            })?;
        }
    }

    let tmp_path = path.with_extension("json.tmp");
    tokio::fs::write(&tmp_path, json_bytes).await.map_err(|err| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!(
                "Failed to write temporary file '{}': {err}",
                tmp_path.display()
            ),
        )
    })?;

    tokio::fs::rename(&tmp_path, path).await.map_err(|err| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to save data file '{}': {err}", path.display()),
        )
    })?;

    Ok(())
}

async fn fetch_handler(State(state): State<AppState>) -> Result<Json<FetchResponse>, AppError> {
    let (post1, post2) = tokio::try_join!(
        fetch_post(&state.client, POST_1_URL),
        fetch_post(&state.client, POST_2_URL),
    )?;

    let posts = vec![post1, post2];
    let serialized = serde_json::to_vec_pretty(&posts).map_err(|err| {
        AppError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to serialize posts to JSON: {err}"),
        )
    })?;

    write_posts_atomically(&state.data_path, &serialized).await?;

    Ok(Json(FetchResponse {
        message: "Fetched posts concurrently and saved to data file.".to_string(),
        file: state.data_path.display().to_string(),
        posts,
    }))
}

#[tokio::main]
async fn main() {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("failed to build HTTP client");

    let data_path = resolve_data_path();
    let state = AppState {
        client,
        data_path: data_path.clone(),
    };

    let app = Router::new()
        .route("/fetch", get(fetch_handler))
        .with_state(state);

    let port = env::var("PORT")
        .ok()
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_PORT.to_string());
    let listen_addr = format!("0.0.0.0:{port}");

    let listener = TcpListener::bind(&listen_addr)
        .await
        .unwrap_or_else(|err| panic!("failed to bind to {listen_addr}: {err}"));

    println!(
        "rust-fetch listening on http://{listen_addr} (writing to {})",
        data_path.display()
    );

    axum::serve(listener, app)
        .await
        .expect("rust-fetch server error");
}
