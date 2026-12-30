//! JSON inside of Rust code.

/// Makes a [`JsonValue`](crate::json::JsonValue) that looks like JSON. Use it as `parse::json::json!`.
///
/// Values can be any expression whose type is [`ToJson`](crate::json::ToJson). A key that is not a
/// literal has to be in parentheses.
///
/// # Examples
///
/// ```
/// use parse::json::json;
/// let size = [0.5_f32, 0.1];
/// let value = json!({"name": "Box", "size": size, "tags": ["a", null, {"deep": true}]});
/// let text = r#"{"name":"Box","size":[0.5,0.1],"tags":["a",null,{"deep":true}]}"#;
/// assert_eq!(value.to_string(), text);
/// assert_eq!(value["tags"][2]["deep"], true);
/// ```
#[macro_export]
macro_rules! json_value {
    (null) => { $crate::json::JsonValue::Null };
    ([ $($all:tt)* ]) => {{
        #[allow(unused_mut, clippy::vec_init_then_push)]
        let list = {
            let mut list = ::std::vec::Vec::<$crate::json::JsonValue>::new();
            $crate::json_items!(list $($all)*);
            list
        };
        $crate::json::JsonValue::Array(list)
    }};
    ({ $($all:tt)* }) => {{
        #[allow(unused_mut)]
        let map = {
            let mut map = $crate::json::Map::new();
            $crate::json_entries!(map $($all)*);
            map
        };
        $crate::json::JsonValue::Object(map)
    }};
    ($value:expr) => { $crate::json::ToJson::to_json(&$value) };
}

/// Adds the values of an array one by one. A bracket can also be the start of an expression, so it
/// only counts as an array if a comma or the end comes after it.
#[doc(hidden)]
#[macro_export]
macro_rules! json_items {
    ($list:ident) => {};
    ($list:ident null $(, $($rest:tt)*)?) => {
        $list.push($crate::json_value!(null));
        $crate::json_items!($list $($($rest)*)?);
    };
    ($list:ident [ $($in:tt)* ] $(, $($rest:tt)*)?) => {
        $list.push($crate::json_value!([ $($in)* ]));
        $crate::json_items!($list $($($rest)*)?);
    };
    ($list:ident { $($in:tt)* } $(, $($rest:tt)*)?) => {
        $list.push($crate::json_value!({ $($in)* }));
        $crate::json_items!($list $($($rest)*)?);
    };
    ($list:ident $value:expr $(, $($rest:tt)*)?) => {
        $list.push($crate::json_value!($value));
        $crate::json_items!($list $($($rest)*)?);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! json_entries {
    ($map:ident) => {};
    ($map:ident $key:tt : null $(, $($rest:tt)*)?) => {
        $map.insert(($key).to_string(), $crate::json_value!(null));
        $crate::json_entries!($map $($($rest)*)?);
    };
    ($map:ident $key:tt : [ $($in:tt)* ] $(, $($rest:tt)*)?) => {
        $map.insert(($key).to_string(), $crate::json_value!([ $($in)* ]));
        $crate::json_entries!($map $($($rest)*)?);
    };
    ($map:ident $key:tt : { $($in:tt)* } $(, $($rest:tt)*)?) => {
        $map.insert(($key).to_string(), $crate::json_value!({ $($in)* }));
        $crate::json_entries!($map $($($rest)*)?);
    };
    ($map:ident $key:tt : $value:expr $(, $($rest:tt)*)?) => {
        $map.insert(($key).to_string(), $crate::json_value!($value));
        $crate::json_entries!($map $($($rest)*)?);
    };
}
