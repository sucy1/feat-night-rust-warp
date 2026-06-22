//! Service macro for declaring routes in a list-like syntax.
//!
//! This module provides the `service!` macro, which allows declaring
//! multiple routes in a declarative way, reducing the need for
//! nested `.and()` and `.or()` calls.

/// Convenient way to declare multiple routes as a service.
///
/// This macro allows you to define multiple routes in a list-like
/// syntax, where each route consists of a path pattern and a handler,
/// automatically combining them with `.or()`.
///
/// Path syntax is the same as [`path!`] macro: string literals match
/// exact path segments, and type identifiers match path parameters.
///
/// # Example
///
/// ```
/// use warp::Filter;
///
/// let list_users = warp::any().map(|| "users list");
/// let get_user = warp::any().map(|_id: u32| "user");
///
/// let routes = warp::service! {
///     "users" => list_users,
///     "users" / u32 => get_user,
/// };
/// ```
///
/// The equivalent code without the macro:
///
/// ```
/// use warp::Filter;
///
/// # let list_users = warp::any().map(|| "users list");
/// # let get_user = warp::any().map(|_id: u32| "user");
///
/// let routes = warp::path!("users")
///     .and(list_users)
///     .or(warp::path!("users" / u32).and(get_user));
/// ```
///
/// [`path!`]: crate::path
#[macro_export]
macro_rules! service {
    ($($routes:tt)*) => ({
        $crate::__internal_service!(@start $($routes)*)
    });
}

#[doc(hidden)]
#[macro_export]
macro_rules! __internal_service {
    (@start $($tokens:tt)*) => {
        $crate::__internal_service!(@parse [] $($tokens)*)
    };

    // Route with more routes after it (handler followed by comma and more routes)
    (@parse [$($path:tt)*] => $handler:expr, $first:tt $($rest:tt)*) => {
        $crate::Filter::or(
            $crate::Filter::and(
                $crate::path!($($path)*),
                $handler
            ),
            $crate::__internal_service!(@start $first $($rest)*)
        )
    };

    // Last route with trailing comma
    (@parse [$($path:tt)*] => $handler:expr,) => {
        $crate::Filter::and(
            $crate::path!($($path)*),
            $handler
        )
    };

    // Last route without trailing comma
    (@parse [$($path:tt)*] => $handler:expr) => {
        $crate::Filter::and(
            $crate::path!($($path)*),
            $handler
        )
    };

    // Muncher: collect path tokens one by one
    (@parse [$($path:tt)*] $token:tt $($rest:tt)*) => {
        $crate::__internal_service!(@parse [$($path)* $token] $($rest)*)
    };
}
