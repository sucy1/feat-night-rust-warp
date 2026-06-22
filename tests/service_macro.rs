#![deny(warnings)]

use std::sync::{Arc, Mutex};
use warp::Filter;

// Helper middleware that tracks if it was called (extracts ())
fn counter_mw(
    counter: Arc<Mutex<u32>>,
) -> impl warp::Filter<Extract = (), Error = std::convert::Infallible> + Clone {
    warp::any()
        .map(move || {
            let mut c = counter.lock().unwrap();
            *c += 1;
        })
        .untuple_one()
}

// Helper middleware that injects a value into the filter chain
fn inject_value<T: Clone + Send + 'static>(
    value: T,
) -> impl warp::Filter<Extract = (T,), Error = std::convert::Infallible> + Clone {
    warp::any().map(move || value.clone())
}

// Simple auth middleware that rejects requests without a header
fn auth() -> impl warp::Filter<Extract = (), Error = warp::Rejection> + Copy {
    // Use optional header and return not_found when missing
    warp::header::optional::<String>("x-auth")
        .and_then(|auth: Option<String>| async move {
        match auth {
            Some(_) => Ok(()),
            None => Err(warp::reject::not_found()),
        }
    })
    .untuple_one()
}

// ============ Basic tests ============

#[tokio::test]
async fn basic_single_route() {
    let _ = pretty_env_logger::try_init();

    // Simple handler using async block (required for .then())
    let routes = warp::service! {
        "hello" => || async { "hello" },
    };

    let req = warp::test::request().path("/hello");
    assert!(req.matches(&routes).await);

    let req = warp::test::request().path("/world");
    assert!(!req.matches(&routes).await);
}

#[tokio::test]
async fn basic_multiple_routes() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        "foo" => || async { "foo" },
        "bar" => || async { "bar" },
    };

    assert!(warp::test::request().path("/foo").matches(&routes).await);
    assert!(warp::test::request().path("/bar").matches(&routes).await);
    assert!(!warp::test::request().path("/baz").matches(&routes).await);
}

// ============ Path parameter extraction tests ============
// NOTE: The order of extracted values is:
// (path_params..., global_middleware_values..., route_middleware_values...)

#[tokio::test]
async fn path_param_single() {
    let _ = pretty_env_logger::try_init();

    // Direct closure handler - receives path params
    let routes = warp::service! {
        "users" / u32 => |id: u32| async move { format!("user {}", id) },
    };

    let res = warp::test::request()
        .path("/users/42")
        .reply(&routes)
        .await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "user 42");
}

#[tokio::test]
async fn path_param_multiple() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        "users" / u32 / "posts" / u32 => |user_id: u32, post_id: u32| async move {
            format!("user {} post {}", user_id, post_id)
        },
    };

    let res = warp::test::request()
        .path("/users/1/posts/42")
        .reply(&routes)
        .await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "user 1 post 42");
}

#[tokio::test]
async fn path_param_mixed_types() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        "items" / String / u32 => |name: String, qty: u32| async move {
            format!("{} x{}", name, qty)
        },
    };

    let res = warp::test::request()
        .path("/items/apple/5")
        .reply(&routes)
        .await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "apple x5");
}

#[tokio::test]
async fn path_param_async_and_then() {
    let _ = pretty_env_logger::try_init();

    async fn get_user(id: u32) -> Result<String, std::convert::Infallible> {
        Ok(format!("user {}", id))
    }

    async fn get_post(user_id: u32, post_id: u32) -> Result<String, std::convert::Infallible> {
        Ok(format!("user {} post {}", user_id, post_id))
    }

    let routes = warp::service! {
        "users" / u32 => |id: u32| async move { get_user(id).await.unwrap() },
        "users" / u32 / "posts" / u32 => |user_id: u32, post_id: u32| async move {
            get_post(user_id, post_id).await.unwrap()
        },
    };

    let res = warp::test::request()
        .path("/users/42")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "user 42");

    let res = warp::test::request()
        .path("/users/10/posts/20")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "user 10 post 20");
}

#[tokio::test]
async fn path_param_wrong_type() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        "users" / u32 => |id: u32| async move { id.to_string() },
    };

    let req = warp::test::request().path("/users/abc");
    assert!(!req.matches(&routes).await);
}

// ============ HTTP Method tests ============

#[tokio::test]
async fn method_get_post() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        GET "users" => || async { "GET users" },
        POST "users" => || async { "POST users" },
    };

    let res = warp::test::request()
        .method("GET")
        .path("/users")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "GET users");

    let res = warp::test::request()
        .method("POST")
        .path("/users")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "POST users");

    let res = warp::test::request()
        .method("DELETE")
        .path("/users")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 405); // Method Not Allowed (path matches, method doesn't)
}

#[tokio::test]
async fn method_all_verbs() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        GET "test" => || async { "GET" },
        POST "test" => || async { "POST" },
        PUT "test" => || async { "PUT" },
        DELETE "test" => || async { "DELETE" },
        PATCH "test" => || async { "PATCH" },
        HEAD "test" => || async { "HEAD" },
        OPTIONS "test" => || async { "OPTIONS" },
    };

    for (method, expected) in &[
        ("GET", "GET"),
        ("POST", "POST"),
        ("PUT", "PUT"),
        ("DELETE", "DELETE"),
        ("PATCH", "PATCH"),
        ("HEAD", "HEAD"),
        ("OPTIONS", "OPTIONS"),
    ] {
        let res = warp::test::request()
            .method(*method)
            .path("/test")
            .reply(&routes)
            .await;
        assert_eq!(res.status(), 200, "method {}", method);
        if *method != "HEAD" {
            assert_eq!(res.body(), *expected, "method {}", method);
        }
    }
}

#[tokio::test]
async fn method_with_path_params() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        GET "users" / u32 => |id: u32| async move { format!("GET user {}", id) },
        PUT "users" / u32 => |id: u32| async move { format!("PUT user {}", id) },
        DELETE "users" / u32 => |id: u32| async move { format!("DELETE user {}", id) },
    };

    for (method, id, expected) in &[
        ("GET", 1, "GET user 1"),
        ("PUT", 2, "PUT user 2"),
        ("DELETE", 3, "DELETE user 3"),
    ] {
        let res = warp::test::request()
            .method(*method)
            .path(&format!("/users/{}", id))
            .reply(&routes)
            .await;
        assert_eq!(res.status(), 200);
        assert_eq!(res.body(), *expected);
    }
}

// ============ Global middleware tests ============

#[tokio::test]
async fn global_middleware_applied() {
    let _ = pretty_env_logger::try_init();

    let counter = Arc::new(Mutex::new(0));

    let routes = warp::service! {
        with(counter_mw(counter.clone()));

        "a" => || async { "a" },
        "b" => || async { "b" },
    };

    // First request
    let _ = warp::test::request().path("/a").reply(&routes).await;
    assert_eq!(*counter.lock().unwrap(), 1);

    // Second request
    let _ = warp::test::request().path("/b").reply(&routes).await;
    assert_eq!(*counter.lock().unwrap(), 2);
}

#[tokio::test]
async fn global_middleware_multiple() {
    let _ = pretty_env_logger::try_init();

    let counter1 = Arc::new(Mutex::new(0));
    let counter2 = Arc::new(Mutex::new(0));

    let routes = warp::service! {
        with(counter_mw(counter1.clone()), counter_mw(counter2.clone()));

        "test" => || async { "test" },
    };

    let _ = warp::test::request().path("/test").reply(&routes).await;

    assert_eq!(*counter1.lock().unwrap(), 1);
    assert_eq!(*counter2.lock().unwrap(), 1);
}

#[tokio::test]
async fn global_middleware_with_method() {
    let _ = pretty_env_logger::try_init();

    let counter = Arc::new(Mutex::new(0));

    let routes = warp::service! {
        with(counter_mw(counter.clone()));

        GET "users" => || async { "users" },
        POST "users" => || async { "created" },
    };

    // GET /users: only matches GET route, counter = 1
    let _ = warp::test::request()
        .method("GET")
        .path("/users")
        .reply(&routes)
        .await;
    assert_eq!(*counter.lock().unwrap(), 1);

    // POST /users: tries GET route first (path matches, counter = 2, method fails),
    // then tries POST route (path matches, counter = 3, method matches)
    // Global middleware runs once per route attempt
    let _ = warp::test::request()
        .method("POST")
        .path("/users")
        .reply(&routes)
        .await;
    assert_eq!(*counter.lock().unwrap(), 3);
}

#[tokio::test]
async fn global_middleware_injects_value() {
    let _ = pretty_env_logger::try_init();

    // Value order: (path_params..., global_values...)
    let routes = warp::service! {
        with(inject_value("global_value".to_string()));

        "test" => |val: String| async move { format!("got {}", val) },
    };

    let res = warp::test::request().path("/test").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "got global_value");
}

#[tokio::test]
async fn global_middleware_with_path_params() {
    let _ = pretty_env_logger::try_init();

    // Value order: (path_params..., global_values...)
    let routes = warp::service! {
        with(inject_value("prefix".to_string()));

        "users" / u32 => |id: u32, prefix: String| async move {
            format!("{}: user {}", prefix, id)
        },
    };

    let res = warp::test::request().path("/users/42").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "prefix: user 42");
}

// ============ Per-route middleware tests ============

#[tokio::test]
async fn per_route_middleware() {
    let _ = pretty_env_logger::try_init();

    let counter_a = Arc::new(Mutex::new(0));
    let counter_b = Arc::new(Mutex::new(0));

    let routes = warp::service! {
        "a" => [counter_mw(counter_a.clone())] => || async { "a" },
        "b" => [counter_mw(counter_b.clone())] => || async { "b" },
    };

    let _ = warp::test::request().path("/a").reply(&routes).await;
    assert_eq!(*counter_a.lock().unwrap(), 1);
    assert_eq!(*counter_b.lock().unwrap(), 0);

    let _ = warp::test::request().path("/b").reply(&routes).await;
    assert_eq!(*counter_a.lock().unwrap(), 1);
    assert_eq!(*counter_b.lock().unwrap(), 1);
}

#[tokio::test]
async fn per_route_middleware_multiple() {
    let _ = pretty_env_logger::try_init();

    let counter1 = Arc::new(Mutex::new(0));
    let counter2 = Arc::new(Mutex::new(0));

    let routes = warp::service! {
        "test" => [
            counter_mw(counter1.clone()),
            counter_mw(counter2.clone()),
        ] => || async { "test" },
    };

    let _ = warp::test::request().path("/test").reply(&routes).await;

    assert_eq!(*counter1.lock().unwrap(), 1);
    assert_eq!(*counter2.lock().unwrap(), 1);
}

#[tokio::test]
async fn per_route_middleware_injects_value() {
    let _ = pretty_env_logger::try_init();

    // Value order: (path_params..., route_values...)
    let routes = warp::service! {
        "test" => [inject_value(42u32)] => |val: u32| async move {
            format!("value {}", val)
        },
    };

    let res = warp::test::request().path("/test").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "value 42");
}

#[tokio::test]
async fn per_route_middleware_with_params() {
    let _ = pretty_env_logger::try_init();

    // Value order: (path_params..., route_values...)
    let routes = warp::service! {
        "users" / u32 => [inject_value("admin".to_string())] => |id: u32, role: String| async move {
            format!("{} user {}", role, id)
        },
    };

    let res = warp::test::request().path("/users/42").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "admin user 42");
}

// ============ Combined middleware tests ============

#[tokio::test]
async fn global_and_per_route_middleware() {
    let _ = pretty_env_logger::try_init();

    let global_counter = Arc::new(Mutex::new(0));
    let route_counter = Arc::new(Mutex::new(0));

    let routes = warp::service! {
        with(counter_mw(global_counter.clone()));

        "a" => [counter_mw(route_counter.clone())] => || async { "a" },
        "b" => || async { "b" },
    };

    // Route a: both middlewares run
    let _ = warp::test::request().path("/a").reply(&routes).await;
    assert_eq!(*global_counter.lock().unwrap(), 1);
    assert_eq!(*route_counter.lock().unwrap(), 1);

    // Route b: only global middleware runs
    let _ = warp::test::request().path("/b").reply(&routes).await;
    assert_eq!(*global_counter.lock().unwrap(), 2);
    assert_eq!(*route_counter.lock().unwrap(), 1);
}

#[tokio::test]
async fn auth_middleware_rejects() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        "public" => || async { "public" },
        "private" => [auth()] => || async { "private" },
    };

    // Public route - no auth needed
    let res = warp::test::request().path("/public").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "public");

    // Private route - no auth header
    let res = warp::test::request().path("/private").reply(&routes).await;
    assert_eq!(res.status(), 404);

    // Private route - with auth header
    let res = warp::test::request()
        .path("/private")
        .header("x-auth", "token123")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "private");
}

// ============ Complex integration tests ============

#[tokio::test]
async fn full_crud_api() {
    let _ = pretty_env_logger::try_init();

    let request_counter = Arc::new(Mutex::new(0));

    let routes = warp::service! {
        with(counter_mw(request_counter.clone()));

        GET "users" => || async { "list users" },
        GET "users" / u32 => |id: u32| async move { format!("get user {}", id) },
        POST "users" => [auth()] => || async { "create user" },
        PUT "users" / u32 => [auth()] => |id: u32| async move { format!("update user {}", id) },
        DELETE "users" / u32 => [auth()] => |id: u32| async move { format!("delete user {}", id) },
    };

    // GET /users
    let res = warp::test::request().path("/users").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "list users");

    // GET /users/42
    let res = warp::test::request().path("/users/42").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "get user 42");

    // POST /users without auth
    // Warp returns 405 because path matches multiple routes (GET "users", POST "users", etc.)
    // but none fully accept the request (method mismatch or auth rejects)
    let res = warp::test::request().method("POST").path("/users").reply(&routes).await;
    assert_eq!(res.status(), 405);

    // POST /users with auth
    let res = warp::test::request()
        .method("POST")
        .path("/users")
        .header("x-auth", "token")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "create user");

    // PUT /users/42 with auth
    let res = warp::test::request()
        .method("PUT")
        .path("/users/42")
        .header("x-auth", "token")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "update user 42");

    // DELETE /users/42 with auth
    let res = warp::test::request()
        .method("DELETE")
        .path("/users/42")
        .header("x-auth", "token")
        .reply(&routes)
        .await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "delete user 42");

    // All requests that reach the path matching phase will trigger the counter.
    // Global middleware runs once per route attempt, not just per successful request.
    // Total: 1 (GET /users) + 1 (GET /users/42) + 2 (POST /users no auth) + 2 (POST /users) + 2 (PUT /users/42) + 3 (DELETE /users/42) = 11
    assert_eq!(*request_counter.lock().unwrap(), 11);
}

#[tokio::test]
async fn complex_value_chain() {
    let _ = pretty_env_logger::try_init();

    // Value order: (path_params..., global_values..., route_values...)
    let routes = warp::service! {
        with(inject_value("global".to_string()));

        "test" / u32 => [inject_value(3.14f64)] => |id: u32, global: String, pi: f64| async move {
            format!("{}: id={}, pi={}", global, id, pi)
        },
    };

    let res = warp::test::request().path("/test/42").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "global: id=42, pi=3.14");
}

#[tokio::test]
async fn handler_with_body_filter() {
    let _ = pretty_env_logger::try_init();

    // Body filters can be added as per-route middleware
    // Value order: (path_params..., body_values...)
    let routes = warp::service! {
        POST "echo" => [warp::body::content_length_limit(1024), warp::body::bytes()] =>
            |body: bytes::Bytes| async move {
                format!("echo: {}", String::from_utf8_lossy(&body))
            },
    };

    let res = warp::test::request()
        .method("POST")
        .path("/echo")
        .body("hello")
        .reply(&routes)
        .await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "echo: hello");
}

#[tokio::test]
async fn handler_with_body_and_path_params() {
    let _ = pretty_env_logger::try_init();

    // Body filters as per-route middleware
    // Value order: (path_params..., body_values...)
    let routes = warp::service! {
        POST "users" / u32 => [warp::body::json::<String>()] =>
            |id: u32, body: String| async move {
                format!("update user {}: {}", id, body)
            },
    };

    let res = warp::test::request()
        .method("POST")
        .path("/users/42")
        .header("content-type", "application/json")
        .body("\"new name\"")
        .reply(&routes)
        .await;

    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "update user 42: new name");
}

#[tokio::test]
async fn no_trailing_comma() {
    let _ = pretty_env_logger::try_init();

    let routes = warp::service! {
        "a" => || async { "a" },
        "b" => || async { "b" }
    };

    assert!(warp::test::request().path("/a").matches(&routes).await);
    assert!(warp::test::request().path("/b").matches(&routes).await);
}

#[tokio::test]
async fn prefix_with_service() {
    let _ = pretty_env_logger::try_init();

    let api = warp::path!("api" / "v1" / ..);

    let routes = api.and(warp::service! {
        GET "users" => || async { "users" },
        GET "posts" => || async { "posts" },
    });

    let res = warp::test::request().path("/api/v1/users").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "users");

    let res = warp::test::request().path("/api/v1/posts").reply(&routes).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.body(), "posts");
}
