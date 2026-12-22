//! What tokens cost: the service's own price, and cached input by the kind of service.

/// SQL for the dollars the row `row` cost at these prices (SQL too, over [`join`]).
///
/// There is one price for input, so what was read from or written to the prompt cache is that
/// price times the published ratio of the kind of service (looked up 2026-12-22). Where services
/// of one kind differ the higher one is used, so the figure is an estimate that does not flatter:
/// - Anthropic: reads 0.1; writes 1.25 (kept five minutes, which is what AnyBot asks for).
/// - `OpenAI`-compatible: reads 0.02 to 0.5, by service and model; writes free or 1.25.
/// - Claude Code: as Anthropic, but it may keep the cache an hour, and writes are then 2.
/// - A service that was deleted: the highest of each.
pub(super) fn sql(row: &str, [price_in, price_out]: [&str; 2]) -> String {
    format!(
        "(({row}.input
           + {row}.cache_read * CASE WHEN s.protocol = 'anthropic' OR s.agent_kind = 'claude'
                                     THEN 0.1 ELSE 0.5 END
           + {row}.cache_write * CASE WHEN s.id IS NULL OR s.agent_kind = 'claude'
                                      THEN 2.0 ELSE 1.25 END) * {price_in}
          + {row}.output * {price_out}) / 1000000.0"
    )
}

/// The tables [`sql`] reads, joined on `row`'s service.
pub(super) fn join(row: &str) -> String {
    format!(
        "LEFT JOIN provider_prices p ON p.provider_id = {row}.provider_id
         LEFT JOIN providers s ON s.id = {row}.provider_id"
    )
}
