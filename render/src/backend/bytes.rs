//! Numbers as the bytes that the graphics card reads.

/// A type without gaps between its numbers, so that all of its bytes may be read.
///
/// Use [`pod!`](crate::pod) for a struct.
///
/// # Safety
///
/// Each byte must belong to a number. Padding has no value, and reading it is undefined behavior.
pub unsafe trait Pod: Copy + 'static {}

// SAFETY: Numbers have no padding, and an array has none between its items.
unsafe impl Pod for u8 {}
unsafe impl Pod for u16 {}
unsafe impl Pod for u32 {}
unsafe impl Pod for f32 {}
unsafe impl<T: Pod, const N: usize> Pod for [T; N] {}

/// The bytes of one value.
#[must_use]
pub fn bytes_of<T: Pod>(value: &T) -> &[u8] {
    cast_slice(std::slice::from_ref(value))
}

/// The bytes of a row of values.
///
/// ```
/// use render::backend::bytes::cast_slice;
///
/// assert_eq!(cast_slice(&[1.0_f32, 2.0]), [1.0_f32, 2.0].map(f32::to_ne_bytes).concat());
/// ```
#[must_use]
pub fn cast_slice<T: Pod>(values: &[T]) -> &[u8] {
    // SAFETY: `Pod` promises that all bytes have a value, and bytes can start anywhere.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), size_of_val(values)) }
}

/// Size of a field, for [`pod!`](crate::pod).
#[doc(hidden)]
#[must_use]
pub const fn field_size<S, T: Pod>(_: fn(&S) -> &T) -> usize {
    size_of::<T>()
}

/// Makes a struct [`Pod`]. The fields have to be complete, in order and without gaps, or it does not
/// compile.
///
/// ```
/// #[repr(C)]
/// #[derive(Clone, Copy)]
/// struct Point {
///     place: [f32; 3],
///     color: u32,
/// }
/// render::pod!(Point: place, color);
/// ```
///
/// ```compile_fail
/// #[repr(C)]
/// #[derive(Clone, Copy)]
/// struct Gap {
///     small: u8,
///     large: u32,
/// }
/// render::pod!(Gap: small, large);
/// ```
#[macro_export]
macro_rules! pod {
    ($name:ident: $($field:ident),+) => {
        const _: () = {
            let mut end = 0;
            $(
                assert!(::std::mem::offset_of!($name, $field) == end);
                end += $crate::backend::bytes::field_size(|all: &$name| &all.$field);
            )+
            assert!(::std::mem::size_of::<$name>() == end);
        };
        // SAFETY: The fields fill the struct, and `field_size` only takes fields that are `Pod`.
        unsafe impl $crate::backend::bytes::Pod for $name {}
    };
}
