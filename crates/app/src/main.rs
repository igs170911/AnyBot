//! The `anybot` executable.

fn main() {
    println!("{}", anybot_core::PRODUCT_NAME);
}

#[cfg(test)]
mod tests {
    #[test]
    fn workspace_builds() {
        assert_eq!(anybot_core::PRODUCT_NAME, "AnyBot");
        assert_eq!(anybot_store::name(), "store");
        assert_eq!(anybot_server::name(), "server");
    }
}
