//! THỬ: cargo run -- demo, xem phần TRAIT OBJECTS DEMO.
//! Hai hàm cố ý minh họa hai cách dispatch; không cần loại bỏ Box khỏi bài học dynamic dispatch.

//! Factory minh họa static/dynamic dispatch, giữ nguyên API ở crate root.
//! Constructor gom việc tạo String và giá trị mặc định tại model.

use crate::{NewsArticle, SocialPost, Summarizable, Summary};

/// impl Summary là một kiểu cụ thể bị ẩn với caller; cả hai nhánh phải cùng kiểu.
pub fn returns_summarizable(switch: bool) -> impl Summary {
    if switch {
        // Kiểu ngoài vẫn là Summarizable, dù dữ liệu bên trong là Article hay Post.
        Summarizable::Article(NewsArticle::new(
            "Example",
            "Vietnam",
            "Tuấn",
            "Example content",
        ))
    } else {
        Summarizable::Post(SocialPost::new("horse_ebooks", "Example post"))
    }
}

/// `Box<dyn Summary>` sở hữu trait object trên heap, cho phép hai kiểu thực sự khác nhau.
pub fn returns_summarizable_v2(switch: bool) -> Box<dyn Summary> {
    if switch {
        // Box cấp phát object; dyn Summary gọi method thông qua dynamic dispatch.
        Box::new(NewsArticle::new(
            "Penguins win the Stanley Cup Championship!",
            "Pittsburgh, PA, USA",
            "Iceberg",
            "The Pittsburgh Penguins once again are the best hockey team in the NHL.",
        ))
    } else {
        // Nhánh này có concrete type SocialPost nhưng cùng được chuyển thành Box<dyn Summary>.
        Box::new(SocialPost::new(
            "horse_ebooks",
            "of course, as you probably already know, people",
        ))
    }
}
