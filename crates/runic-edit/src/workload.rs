pub fn workload(size: usize) -> String {
    let block = format!(
        "{}{}\n\n",
        "> - **hit *東京*** [hit](url) `café`\n\n".repeat(12),
        "hit é ".repeat(240)
    );
    block.repeat(size.div_ceil(block.len()))
}
