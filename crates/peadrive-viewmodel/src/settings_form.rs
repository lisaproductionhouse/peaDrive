//! Hộp thoại "Cài đặt peaDrive" (Ctrl/⌘ + ,). Giá trị ngoài khoảng được lõi kẹp lại khi lưu.

use peadrive_core::config::Settings;

pub const TITLE: &str = "Cài đặt peaDrive";
pub const SUBTITLE: &str = "Hiệu năng tải và tuỳ chọn cá nhân. Phím tắt: Ctrl/⌘ + ,";
pub const SECTION_PERFORMANCE: &str = "HIỆU NĂNG";
pub const SECTION_QUOTA: &str = "QUOTA & TOÀN VẸN";
pub const RAM_HINT: &str = "RAM tối đa cho ring buffer ≈ worker × ring × số file song song.";
pub const SAVED: &str = "Đã lưu cài đặt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberField {
    Workers,
    ChunkMib,
    RingMib,
    ParallelFiles,
}

impl NumberField {
    pub const ALL: [NumberField; 4] = [Self::Workers, Self::ChunkMib, Self::RingMib, Self::ParallelFiles];

    pub fn label(self) -> &'static str {
        match self {
            Self::Workers => "WORKER MỖI FILE (1–32)",
            Self::ChunkMib => "CHUNK (MiB)",
            Self::RingMib => "RING BUFFER MỖI WORKER (MiB)",
            Self::ParallelFiles => "FILE TẢI SONG SONG (1–8)",
        }
    }

    pub fn get(self, s: &Settings) -> u64 {
        match self {
            Self::Workers => s.workers as u64,
            Self::ChunkMib => s.chunk_mib,
            Self::RingMib => s.ring_mib as u64,
            Self::ParallelFiles => s.parallel_files as u64,
        }
    }

    /// Ô trống hoặc không phải số → giữ giá trị cũ.
    pub fn apply(self, s: &mut Settings, text: &str) {
        let Ok(n) = text.trim().parse::<u64>() else { return };
        if n == 0 {
            return;
        }
        match self {
            Self::Workers => s.workers = n as usize,
            Self::ChunkMib => s.chunk_mib = n,
            Self::RingMib => s.ring_mib = n as usize,
            Self::ParallelFiles => s.parallel_files = n as usize,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    CopyFallback,
    KeepCopy,
    VerifyMd5,
}

impl Toggle {
    pub const ALL: [Toggle; 3] = [Self::CopyFallback, Self::KeepCopy, Self::VerifyMd5];

    pub fn label(self) -> &'static str {
        match self {
            Self::CopyFallback => "Khi file hết quota tải: copy vào Drive cá nhân rồi tải bản copy (cần dung lượng trống trong Drive của bạn)",
            Self::KeepCopy => "Giữ lại bản copy trong Drive sau khi tải xong (mặc định: xoá)",
            Self::VerifyMd5 => "Kiểm tra MD5 sau khi tải",
        }
    }

    pub fn value(self, s: &mut Settings) -> &mut bool {
        match self {
            Self::CopyFallback => &mut s.copy_fallback,
            Self::KeepCopy => &mut s.keep_copy,
            Self::VerifyMd5 => &mut s.verify_md5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_into_the_fields() {
        let mut s = Settings::default();
        NumberField::Workers.apply(&mut s, " 12 ");
        NumberField::ChunkMib.apply(&mut s, "abc");
        assert_eq!((NumberField::Workers.get(&s), NumberField::ChunkMib.get(&s)), (12, Settings::default().chunk_mib));
        *Toggle::VerifyMd5.value(&mut s) = false;
        assert!(!s.verify_md5);
    }
}
