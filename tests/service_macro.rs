#![deny(warnings)]

use warp::Filter;

#[tokio::test]
async fn service_single_route() {
    let _ = pretty_env_logger::try_init();

    let hello = warp::any().map(|| "hello");

    let routes = warp::service! {
        "hello" => hello,
    };

    let req = warp::test::request().path("/hello");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/world");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn service_multiple_routes() {
    let _ = pretty_env_logger::try_init();

    let foo = warp::any().map(|| "foo");
    let bar = warp::any().map(|| "bar");

    let routes = warp::service! {
        "foo" => foo,
        "bar" => bar,
    };

    let req = warp::test::request().path("/foo");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/bar");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/baz");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn service_with_path_params() {
    let _ = pretty_env_logger::try_init();

    let list = warp::any().map(|| "list");
    let get = warp::any().map(|| "get");

    let routes = warp::service! {
        "users" => list,
        "users" / u32 => get,
    };

    let req = warp::test::request().path("/users");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/users/42");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/users/abc");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn service_nested_paths() {
    let _ = pretty_env_logger::try_init();

    let api_users = warp::any().map(|| "api users");
    let api_posts = warp::any().map(|| "api posts");

    let routes = warp::service! {
        "api" / "users" => api_users,
        "api" / "posts" => api_posts,
    };

    let req = warp::test::request().path("/api/users");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/api/posts");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/api");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn service_trailing_comma() {
    let _ = pretty_env_logger::try_init();

    let hello = warp::any().map(|| "hello");
    let world = warp::any().map(|| "world");

    let routes = warp::service! {
        "hello" => hello,
        "world" => world
    };

    let req = warp::test::request().path("/hello");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/world");
    assert!(req.matches(&routes).await);
}

#[tokio::test]
async fn service_with_multiple_params() {
    let _ = pretty_env_logger::try_init();

    let add = warp::any().map(|| "add");

    let routes = warp::service! {
        "add" / u32 / u32 => add,
    };

    let req = warp::test::request().path("/add/2/3");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/add/2/abc");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn service_empty_path() {
    let _ = pretty_env_logger::try_init();

    let index = warp::any().map(|| "index");

    let routes = warp::service! {
        => index,
    };

    let req = warp::test::request().path("/");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/foo");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn service_prefix_path() {
    let _ = pretty_env_logger::try_init();

    let users_list = warp::any().map(|| "list");
    let users_get = warp::any().map(|| "user");

    let prefix = warp::path!("api" / "v1" / ..);
    let routes = prefix.and(warp::service! {
        "users" => users_list,
        "users" / u32 => users_get,
    });

    let req = warp::test::request().path("/api/v1/users");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/api/v1/users/42");
    assert!(req.matches(&routes).await);
}

#[tokio::test]
async fn service_three_routes() {
    let _ = pretty_env_logger::try_init();

    let a = warp::any().map(|| "a");
    let b = warp::any().map(|| "b");
    let c = warp::any().map(|| "c");

    let routes = warp::service! {
        "a" => a,
        "b" => b,
        "c" => c,
    };

    assert!(warp::test::request().path("/a").matches(&routes).await);
    assert!(warp::test::request().path("/b").matches(&routes).await);
    assert!(warp::test::request().path("/c").matches(&routes).await);
    assert!(!warp::test::request().path("/d").matches(&routes).await);
}

#[tokio::test]
async fn service_and_method_filters() {
    let _ = pretty_env_logger::try_init();

    let get_handler = warp::get().map(|| "GET");
    let post_handler = warp::post().map(|| "POST");

    let routes = warp::service! {
        "api" / "users" => get_handler,
        "api" / "users" => post_handler,
    };

    let req = warp::test::request().method("GET").path("/api/users");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().method("POST").path("/api/users");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().method("DELETE").path("/api/users");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn service_map_handler() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        "hello" => warp::any().map(|| "hello world"),
    };

    let res = warp::test::request()
        .path("/hello")
        .reply(&routes)
        .await;

    assert_eq!(res.status(), 200);
}
