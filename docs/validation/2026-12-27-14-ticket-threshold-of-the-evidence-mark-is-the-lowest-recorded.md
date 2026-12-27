# 2026-12-27: Ticket threshold of the evidence mark is the lowest recorded real price


The mark "outside evidence" of a ticket price (`beyond_evidence`) now lies below the lowest price of a yearly ticket in the record, in prices of 2020, computed from the price tables (`docs/research/klimaticket.md`, decision 7): national ticket 885.0 EUR (2024), tickets of the states 284.8 EUR (Vienna 2025). Before it lay at a fixed 365 EUR, a price in the money of its time, which recorded prices undercut.

Tests (`cargo test -p upstream-game -p upstream-godot ticket`): every recorded price of every ticket and year is at or above its threshold; a price one EUR below it is marked. No response or effect of the ticket model changed, so the results of section 11 stand as they are; between 365 and 885 EUR a price of the national ticket that the player sets is now marked.
