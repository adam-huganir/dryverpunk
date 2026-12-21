//! Row streams declared as plain structs.

use super::fields::FieldWriter;
use super::schema::Schema;

/// A value a [`FieldWriter`] can write, filling [`Put::COUNT`] channels.
pub trait Put {
    const COUNT: usize;
    fn put(&self, w: &mut FieldWriter<'_>);
}

impl Put for f32 {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.f32(*self);
    }
}

impl Put for bool {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.bool(*self);
    }
}

impl Put for String {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.str(self);
    }
}

macro_rules! put_ints {
    ($($t:ty),*) => {$(
        impl Put for $t {
            const COUNT: usize = 1;
            fn put(&self, w: &mut FieldWriter<'_>) {
                w.int(i64::from(*self));
            }
        }
    )*};
}
put_ints!(u8, i8, u16, i16, u32, i32);

impl Put for u64 {
    const COUNT: usize = 1;
    fn put(&self, w: &mut FieldWriter<'_>) {
        w.int(i64::try_from(*self).unwrap_or(i64::MAX));
    }
}

impl<T: Put, const N: usize> Put for [T; N] {
    const COUNT: usize = N * T::COUNT;
    fn put(&self, w: &mut FieldWriter<'_>) {
        for v in self {
            v.put(w);
        }
    }
}

/// A row stream declared with [`drvp_stream!`](crate::drvp_stream).
pub trait Stream {
    fn schema() -> Schema;
    fn write(&self, w: &mut FieldWriter<'_>);
}

/// Doc comment lines as one description.
pub fn doc_text(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Declare a row stream as a struct, one channel per field: its Rust type, its channel type,
/// its unit and, for an array, optionally its element names. Doc comments become descriptions.
///
/// ```
/// use dryverpunk_record::drvp::{self, Stream, Ty};
/// dryverpunk_record::drvp_stream! {
///     /// Example.
///     pub struct Demo: "demo" {
///         /// Forward speed.
///         speed: f32 = Ty::F32, "m/s";
///         /// Spring compression.
///         susp: [f32; 4] = drvp::q16(0.0, 0.5), "m", drvp::WHEELS;
///     }
/// }
/// assert_eq!(Demo::schema().channels.len(), 5);
/// ```
#[macro_export]
macro_rules! drvp_stream {
    (
        $(#[doc = $sdoc:literal])*
        $vis:vis struct $name:ident : $sname:literal {
            $(
                $(#[doc = $doc:literal])*
                $field:ident : $rty:ty = $kind:expr, $unit:literal $(, $elems:expr)? ;
            )*
        }
    ) => {
        $(#[doc = $sdoc])*
        #[derive(Clone, Debug, Default, PartialEq)]
        $vis struct $name {
            $( $(#[doc = $doc])* pub $field: $rty, )*
        }

        impl $crate::drvp::Stream for $name {
            fn schema() -> $crate::drvp::Schema {
                let mut s = $crate::drvp::Schema::rows(
                    $sname,
                    &$crate::drvp::doc_text(&[$($sdoc),*]),
                );
                $(
                    s.add_array(
                        stringify!($field),
                        <$rty as $crate::drvp::Put>::COUNT,
                        $crate::drvp_stream!(@elems $($elems)?),
                        $kind,
                        $unit,
                        &$crate::drvp::doc_text(&[$($doc),*]),
                    );
                )*
                s
            }

            fn write(&self, w: &mut $crate::drvp::FieldWriter<'_>) {
                $( $crate::drvp::Put::put(&self.$field, w); )*
            }
        }
    };
    (@elems) => { &[] };
    (@elems $e:expr) => { &$e };
}

#[cfg(test)]
mod tests {
    use super::super::fields::Mode;
    use super::super::{Ty, WHEELS, q16};
    use super::*;

    crate::drvp_stream! {
        /// A test stream.
        pub struct Demo: "demo" {
            /// Speed,
            /// forward.
            speed: f32 = Ty::F32, "m/s";
            susp: [f32; 4] = q16(0.0, 0.5), "m", WHEELS;
            gear: i8 = Ty::I8, "";
            raw: [[i16; 2]; 2] = Ty::I16, "";
            on: bool = Ty::Bool, "";
        }
    }

    #[test]
    fn macro_builds_schema_and_writes_in_order() {
        let s = Demo::schema();
        assert_eq!(
            (s.name.as_str(), s.desc.as_str()),
            ("demo", "A test stream.")
        );
        let names: Vec<_> = s.channels.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "speed", "susp_fl", "susp_fr", "susp_rl", "susp_rr", "gear", "raw_0", "raw_1",
                "raw_2", "raw_3", "on"
            ]
        );
        assert_eq!(s.channels[0].desc, "Speed, forward.");

        let tys: Vec<Ty> = s.channels.iter().map(|c| c.ty.clone()).collect();
        let mut buf = Vec::new();
        let demo = Demo {
            speed: 1.0,
            susp: [0.0, 0.25, 0.5, f32::NAN],
            gear: -1,
            raw: [[1, 2], [3, 4]],
            on: true,
        };
        let mut w = FieldWriter::new(&tys, &mut buf, Mode::Row, None);
        demo.write(&mut w);
        assert_eq!(w.written(), tys.len());
        assert_eq!(buf.len(), s.row_len());
        assert_eq!(&buf[4..6], &0u16.to_le_bytes());
        assert_eq!(&buf[10..12], &u16::MAX.to_le_bytes());
        assert_eq!(buf[12] as i8, -1);
        assert_eq!(buf.last(), Some(&1));
    }
}
