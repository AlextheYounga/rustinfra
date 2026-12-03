use std::fmt;

/// Unix file permission and special-mode bits.
///
/// Construct modes from actual Unix bits, using Rust's octal literal syntax:
///
/// ```
/// use rustinfra::api::FileMode;
/// use rustinfra::operations::files::FileInput;
///
/// let mut input = FileInput::new("/etc/example.conf");
/// input.mode = FileMode::from_bits(0o640);
/// ```
///
/// This renders as `640` when passed to `chmod`.
/// Raw integers are intentionally rejected by operation inputs:
///
/// ```compile_fail
/// use rustinfra::operations::files::FileInput;
///
/// let mut input = FileInput::new("/etc/example.conf");
/// input.mode = Some(0o640);
/// ```
#[derive(Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct FileMode(u16);

impl FileMode {
    /// Typical mode for a private file (`0600`).
    pub const OWNER_READ_WRITE: Self = Self(0o600);
    /// Typical mode for a private directory (`0700`).
    pub const OWNER_READ_WRITE_EXECUTE: Self = Self(0o700);
    /// Typical mode for a generally readable file (`0644`).
    pub const DEFAULT_FILE: Self = Self(0o644);
    /// Typical mode for a generally accessible directory (`0755`).
    pub const DEFAULT_DIRECTORY: Self = Self(0o755);

    /// Creates a mode from Unix permission bits, or returns `None` if unsupported
    /// bits outside `0o7777` are set.
    #[must_use]
    pub const fn from_bits(bits: u16) -> Option<Self> {
        if bits & !0o7777 == 0 { Some(Self(bits)) } else { None }
    }

    /// Returns the underlying Unix permission bits.
    #[must_use]
    pub const fn bits(self) -> u16 {
        self.0
    }
}

impl fmt::Debug for FileMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "FileMode(0o{:o})", self.0)
    }
}

impl fmt::Display for FileMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:o}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::FileMode;

    #[test]
    fn unix_bits_render_as_chmod_octal_digits() {
        let mode = FileMode::from_bits(0o4750).unwrap();

        assert_eq!(mode.to_string(), "4750");
        assert_eq!(mode.bits(), 0o4750);
        assert_eq!(format!("{mode:?}"), "FileMode(0o4750)");
        assert_eq!(FileMode::from_bits(0o700).unwrap().to_string(), "700");
    }

    #[test]
    fn bits_outside_permissions_and_special_modes_are_rejected() {
        assert_eq!(FileMode::from_bits(0o10_000), None);
    }
}
