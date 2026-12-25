//! Read-only protocol diagnostic: no saved login and no media download.
use downkyi_core::bilibili::Bilibili;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = std::env::args()
        .nth(1)
        .ok_or("Usage: inspect <Bilibili content address>")?;
    let client = Bilibili::new(String::new())?;
    let content = client.resolve(&input).await?;
    println!("{} · {} 个分集", content.title, content.pages.len());
    println!("首个分集时长：{} 秒", content.pages[0].duration);
    let page = content
        .pages
        .iter()
        .find(|p| p.cid == content.preferred_cid)
        .unwrap_or(&content.pages[0]);
    println!("已选第 {} 项 · {}", page.index, page.kind);
    let playback = client.discover(page).await?;
    for quality in playback.qualities {
        println!("{} · {}", quality.label, quality.codec_label);
    }
    Ok(())
}
