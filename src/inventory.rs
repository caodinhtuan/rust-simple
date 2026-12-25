//! THỬ: cargo run -- learn 13; cargo test inventory.
//! `&self` chỉ mượn để đọc, `&mut self` cho phép thay đổi stock, Self là Inventory.

//! Inventory bảo đảm chỉ phát áo còn tồn kho và giảm kho đúng một lần.
//! Lưu số lượng theo màu để lookup/giveaway O(1), không quét Vec mỗi lần.

// ShirtColor không chứa heap allocation: Copy sao chép giá trị enum nhỏ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShirtColor {
    Red,
    Blue,
}

// Default tự tạo red=0, blue=0; Clone tạo inventory độc lập, không chia stock.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    // Field private buộc thay đổi kho đi qua API kiểm soát.
    red: usize,
    blue: usize,
}

impl Inventory {
    /// Nhận array/Vec/iterator mà không bắt caller cấp phát Vec mới.
    /// IntoIterator nhận array/Vec/iterator. Hàm tiêu thụ iterator và đếm mỗi màu một lần.
    pub fn new(shirts: impl IntoIterator<Item = ShirtColor>) -> Self {
        // mut cho phép tăng counter; default bắt đầu từ kho rỗng.
        let mut inventory = Self::default();
        // for tự gọi into_iter; mỗi lượt nhận một ShirtColor, không phải reference.
        for color in shirts {
            // Match exhaustively hai màu; thêm variant mới sẽ buộc cập nhật các nhánh.
            // Màu đã được xác nhận còn hàng nên phép -= 1 không làm counter âm/underflow.
            match color {
                ShirtColor::Red => inventory.red += 1,
                ShirtColor::Blue => inventory.blue += 1,
            }
        }
        inventory
    }

    /// Match trả số lượng màu được hỏi, không đổi inventory.
    pub const fn stock(&self, color: ShirtColor) -> usize {
        match color {
            ShirtColor::Red => self.red,
            ShirtColor::Blue => self.blue,
        }
    }

    /// &&: cả red và blue phải bằng 0 mới là hết hàng.
    pub const fn is_empty(&self) -> bool {
        self.red == 0 && self.blue == 0
    }

    /// None khi hết hàng; nếu hòa và còn hàng thì chọn Blue.
    pub const fn most_stocked(&self) -> Option<ShirtColor> {
        if self.is_empty() {
            None
        // Nếu stock bằng nhau và khác 0, nhánh else chọn Blue theo quy tắc cố định.
        } else if self.red > self.blue {
            Some(ShirtColor::Red)
        } else {
            Some(ShirtColor::Blue)
        }
    }

    /// Ưu tiên màu còn hàng; fallback theo stock rồi giảm số lượng đúng một áo.
    pub fn giveaway(
        &mut self,
        preference: Option<ShirtColor>,
    ) -> Option<ShirtColor> {
        // or_else chỉ chạy khi cần fallback; ? trả None nếu kho trống.
        // filter giữ Some chỉ khi predicate đúng; or_else tính fallback lười khi còn None.
        let color = preference
            .filter(|color| self.stock(*color) > 0)
            // || là closure không tham số, mượn self; ? trên Option thoát hàm với None nếu hết hàng.
            .or_else(|| self.most_stocked())?;
        match color {
            ShirtColor::Red => self.red -= 1,
            ShirtColor::Blue => self.blue -= 1,
        }
        // Kết quả Some nghĩa là đã cấp đúng một áo và đã trừ stock, không chỉ gợi ý màu.
        Some(color)
    }
}
