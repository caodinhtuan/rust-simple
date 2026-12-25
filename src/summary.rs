//! THỬ: cargo run -- learn 10; cargo run -- demo.
//! Trait là hợp đồng hành vi, struct là dữ liệu, impl Trait for Type gắn hành vi vào dữ liệu.

//! Trait Summary tách hành vi khỏi kiểu dữ liệu cụ thể.
//! String sở hữu nội dung, nên model không bị ràng buộc lifetime của input.

/// Hành vi chung: mỗi kiểu quyết định cách tóm tắt dữ liệu của mình.
pub trait Summary {
    /// Giá trị mặc định được dùng khi kiểu triển khai không ghi đè method này.
    // &self không lấy mất object; String mới là kết quả có ownership độc lập.
    fn summarize(&self) -> String {
        String::from("(Read more...)")
    }
}

/// Bài báo sở hữu headline, location, author và content.
// derive sinh code Debug/Clone/so sánh; Clone của String sao chép nội dung, không phải borrow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsArticle {
    /// Tiêu đề được sở hữu bởi bài báo; model sống được sau khi biến input hết scope.
    pub headline: String,
    /// Địa điểm của bài báo, được đưa vào summary trong dấu ngoặc.
    pub location: String,
    /// Tên tác giả, không phải reference tới biến tạm ở caller.
    pub author: String,
    /// Nội dung gốc được giữ trong model; summary không nhất thiết hiển thị toàn bộ.
    pub content: String,
}

/// Cùng một trait, nhưng bài báo có cách hiển thị khác bài đăng mạng xã hội.
impl Summary for NewsArticle {
    fn summarize(&self) -> String {
        // format! tạo String; khác println!/writeln! là chưa ghi ra terminal.
        format!("{}, by {} ({})", self.headline, self.author, self.location)
    }
}

/// Bài đăng mới mặc định không phải reply/repost; dùng new để không lặp giá trị mặc định.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocialPost {
    /// Tên người đăng; constructor nhận &str hoặc String rồi lưu String sở hữu.
    pub username: String,
    /// Nội dung bài đăng; summary hiển thị username và text này.
    pub content: String,
    /// true nếu bài đăng là trả lời; constructor mới đặt mặc định false.
    pub reply: bool,
    /// true nếu là đăng lại; đây là dữ liệu, không tự chạy logic repost.
    pub repost: bool,
}

impl Summary for SocialPost {
    fn summarize(&self) -> String {
        format!("{}: {}", self.username, self.content)
    }
}

/// Một kiểu chung chứa Article hoặc Post, không cần Box như dynamic dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Summarizable {
    // Variant chứa toàn bộ NewsArticle; enum giữ quyền sở hữu article bên trong.
    Article(NewsArticle),
    Post(SocialPost),
}

/// Enum chuyển việc tóm tắt cho dữ liệu thực sự bên trong, không sao chép dữ liệu đó.
impl Summary for Summarizable {
    fn summarize(&self) -> String {
        // self là &Summarizable; match tự mượn article/post, không move field ra khỏi enum.
        match self {
            Summarizable::Article(article) => article.summarize(),
            Summarizable::Post(post) => post.summarize(),
        }
    }
}

impl NewsArticle {
    /// `Into<String>` nhận được cả `&str` và `String`; String đã sở hữu được move vào model.
    // impl Into<String> chấp nhận &str (copy text) hoặc String (move allocation có sẵn).
    pub fn new(
        headline: impl Into<String>,
        location: impl Into<String>,
        author: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            // into chuyển input về String; kiểu field bên trái giúp compiler suy luận kiểu đích.
            headline: headline.into(),
            location: location.into(),
            author: author.into(),
            content: content.into(),
        }
    }
}

impl SocialPost {
    /// Caller chỉ truyền dữ liệu cần thiết; constructor gán mặc định cho hai cờ boolean.
    pub fn new(
        username: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            username: username.into(),
            content: content.into(),
            reply: false,
            repost: false,
        }
    }
}
