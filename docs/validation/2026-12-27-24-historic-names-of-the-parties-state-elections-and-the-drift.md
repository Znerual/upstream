# 2026-12-27: Historic names of the parties, state elections and the drift of small parties

Page: `docs/modules/politics-voters.md`, sections 18 and 19. Behind the switch `[coupling] elections`, which is off.

**Names.** `regions/austria/politics/names.csv` has 26 rows (12 names that the game shows, 14 offshoots and names on a ballot), each with its source. 16 dates are exact to the day, 3 to the month, 7 to the year; the days of the renaming of the SPÖ in 1991 and of the Greens in 1993 were not found. The test `a_party_has_the_name_of_its_time` holds that the names of a camp follow each other without a gap, that every party leader of `persons.csv` led a party with a name at that time, and that no shown name contains the family name of a person.

**State elections.** The spread of the next election of each state comes from 200 draws and leaves the campaign as it was (test `the_view_of_the_states_moves_nothing`).

**Drift of small camps.** Median share of the camp `com` at the 27th national election from 1961, 150 seeds:

| Variant | Share |
|---|---|
| as frozen | 10.1 % |
| no random walk of the families abroad | 9.4 % |
| no chance at all | 6.6 % |
| the same chance with its mean kept | 1.0 % |

**Cause:** the chance `exp(d z)` keeps the median of one election and raises the mean of a small share; over many elections the surplus adds up. This is a property of the frozen model and not of the coupling. **Not corrected:** the model is frozen until its test. Proposal for the next freeze in section 19.
