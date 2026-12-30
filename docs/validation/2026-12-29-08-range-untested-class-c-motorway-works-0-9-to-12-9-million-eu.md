# 2026-12-29: Range, untested (class C): motorway works, 0.9 to 12.9 million EUR from 354 contracts

Pages: `docs/research/transport.md`, sections 26 to 28; `docs/design/feature-classes.md`, section 14. Row `motorway_works` of `regions/common/feature_classes.toml`, rules in `regions/austria/transport_works.toml`.

## Attempt at class A

The law was frozen in commit 97e10d70. Every rule that could be tested held on two unseen parts of the record (2022 to 2026): number, place, size, money and days. The payer was right in 14 of 14 tender families, but the protocol asked for 20 families; a search in older calls found 15 unseen ones, so that test was not run (section 28).

## Cases

354 contracts of ASFINAG from 0.75 million EUR (prices of 2024), 2019 to 2021, from the core data of procurement (CC BY 4.0, data.gv.at).

## Range

0.9 to 12.9 million EUR for one contract (10 to 90 %, median 2.2), 122.5 contracts a year on the motorways and expressways, 276 days in the median. Known faults: the largest contracts are too small (the 90 % point is 0.60 of the unseen one), and only the median of the days was tested. The graph of the game has 2,505 km of main roads and ASFINAG 2,232 km; the yearly number is spread over the km of the graph.

## What it acts on

Nothing. The section "Transport this season" of the Economy window lists the largest running works with road section, value, days and payer. They close no line, slow no traffic and cost no budget. Nothing is saved.

## Campaigns at both ends of the range

The works act on nothing: they follow from the seed of the campaign and the season for display only and nothing is saved, so there are no two ends to compare.

## What would move it to class A

Five more unseen tender families of motorways, from calls of 2027, with the payer right in 80 % of at least 20. An effect on traffic would need speeds or lost time at works from ASFINAG.
