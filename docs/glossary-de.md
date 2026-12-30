# Glossary of the German version

One German term per thing. The terms follow the usage of the Austrian water administration (BML,
Umweltbundesamt, Hydrographischer Dienst, Wasserrechtsgesetz 1959). Change a term here first, then in
`frontend/lang/de/*.po`.

## Style

- Short, active sentences with one idea. Translate the meaning, not the words.
- The guided tour and the introduction address the player with "du". Everywhere else the text stays neutral:
  an infinitive ("Einheit anklicken"), "das Land", "das eigene Netz". Advisors say "wir".
- Umlauts and ß as in Austrian spelling ("Straße", "Maß"), quotation marks „ “.
- Numbers: decimal comma, point between thousands, a space before % and units. Units stay (m³/s, mg/l, MW);
  "a day", "a year" become "pro Tag", "pro Jahr". "million" is "Mio.", "billion" is "Mrd.".
- Buttons: one or two words, an infinitive ("Beauftragen", "Aufheben").
- Compounds longer than about 20 letters get a hyphen at a natural joint in narrow places
  ("Trinkwasser-Aufbereitung").

## The game

| English | German | Note |
|---|---|---|
| season (a turn) | Jahreszeit | not "Saison" |
| Next season | Nächste Jahreszeit | |
| season report | Bericht | |
| seed (of a game) | Startzahl | |
| unit, unit catchment | Teilgebiet | a Teileinzugsgebiet |
| catchment | Einzugsgebiet | |
| map view | Ansicht | "Kartenansichten" as a heading |
| inspector | Auskunft | |
| town, settlement | Ort | "Stadt" only for the capital and cities |
| town (land class) | Siedlung | |
| build | bauen | |
| order (noun, verb) | Auftrag, beauftragen | |
| preview, preview effect | Vorschau, Wirkung zeigen | |
| project, works | Projekt, Anlage | |
| research | Forschung, erforschen | |
| law, to enact, repeal | Gesetz, beschließen, aufheben | |
| motion | Antrag | |
| enforcement, compliance | Vollzug, Einhaltung | |
| political capital | politisches Kapital | |
| approval | Zustimmung | |
| standing, reputation | Ansehen | |
| credibility | Glaubwürdigkeit | |
| water fund | Wasserfonds | |
| budget, treasury | Budget, Kasse | |
| debt, reserve | Schulden, Rücklage | |
| levy | Abgabe | |
| water tariff | Wassergebühr | |
| grant | Förderung | |
| camp | Lager | names without an article: "Lager Stadt", "mit Lager Land"; "Your camp" is "das eigene Lager" |
| bill of the government | Vorhaben | listed after a colon: "„Wassergebühr“ verschärfen" |
| government, coalition, junior partner | Regierung, Koalition, Juniorpartner | |
| seat, term | Sitz, Amtszeit | |
| campaign, scenario, sandbox | Kampagne, Szenario, Sandbox | |
| untested range (mark of class C) | ungeprüfte Spanne | `docs/design/feature-classes.md`, section 6 |
| scenario event | Szenario-Ereignis | drawn, without a cause in the game |
| debrief | Bilanz | |
| save (noun) | Spielstand | |
| Day Zero | Tag Null | the day the capital runs dry |
| advisor | Berater | |
| treaty | Abkommen | |
| neighbour | Nachbar, Nachbarland | |
| upstream, downstream (country) | Oberlieger, Unterlieger | |
| upstream, downstream (river) | flussaufwärts, flussabwärts | |

## Water and rivers

| English | German | Note |
|---|---|---|
| discharge, river flow | Abfluss | |
| outlet discharge | Abfluss am Gebietsauslass | |
| mean flow | Mittelwasser | |
| low flow, mean annual low flow | Niederwasser, mittleres Jahresniederwasser (MJNQt) | |
| flood, flash flood | Hochwasser, Sturzflut | |
| n-year flood | n-jährliches Hochwasser | |
| flood map, return period | Hochwasserkarte, Jährlichkeit | "Jährlichkeit" for the return period in years |
| flood zone, HQ30 zone, HQ100 zone | Hochwasserzone, HQ30-Zone, HQ100-Zone | the area a flood of that return period floods (Hochwasserabflussbereich) |
| building ban in flood zones | Bauverbot in Hochwasserzonen | Widmungs- und Bauverbot of the spatial planning laws of the Länder |
| groundwater protection zone | Grundwasserschutzgebiet | Wasserschutzgebiet (WRG § 34); "Schongebiet" for the wider zone |
| recharge area (of an intake) | Einzugsgebiet (eines Brunnens oder einer Quelle) | not "Neubildungsgebiet" |
| nitrogen surplus | Stickstoffüberschuss | |
| building land, new building land | Bauland, neues Bauland | Widmung im Flächenwidmungsplan |
| settlement boundary | Siedlungsgrenze | regionale Raumordnungsprogramme der Länder |
| land take | Bodenverbrauch | Flächeninanspruchnahme in the UBA statistics; "Versiegelung" only for sealing |
| retention area | Retentionsfläche | rot-gelb schraffierte Funktionsbereiche (WRG-GZPV § 10) |
| built-up land | bebaute Fläche | |
| minimum flow, environmental flow | Mindestabfluss, ökologischer Mindestabfluss | |
| residual flow | Restwasser | below a diversion |
| diversion (hydropower) | Ausleitung | |
| hydropeaking, peaking | Schwall | "Schwall und Sunk" in explanations |
| groundwater, aquifer | Grundwasser, Grundwasserleiter | |
| groundwater body | Grundwasserkörper | |
| head (groundwater) | Grundwasserstand | |
| water table depth | Flurabstand | |
| limit level (groundwater) | Grenzwasserstand | the term of the authority of the district Neusiedl am See |
| recharge | Grundwasserneubildung | |
| managed recharge | Grundwasseranreicherung | |
| spring (water) | Quelle | the season is "Frühling" |
| karst | Karst | |
| precipitation, rain, snowfall | Niederschlag, Regen, Schneefall | |
| evapotranspiration, evaporation | Verdunstung | |
| snow water equivalent | Schneewasserwert | |
| soil moisture, soil frost | Bodenfeuchte, Bodenfrost | |
| sediment, suspended sediment | Feinsediment, Schwebstoffe | |
| turbidity | Trübung | |
| faecal bacteria | Fäkalbakterien | |
| nitrate, phosphorus | Nitrat, Phosphor | |
| ecological status | ökologischer Zustand | |
| high, good, moderate, poor, bad | sehr gut, gut, mäßig, unbefriedigend, schlecht | classes of the Wasserrahmenrichtlinie |
| barrier, impassable | Querbauwerk, nicht fischpassierbar | |
| fish pass | Fischaufstiegshilfe | button "Fischaufstieg" |
| impounded reach | Stau, Staubereich | |
| floodplain | Au, Auen | |
| reconnect a floodplain | Auen anbinden | |
| river restoration, restored | Renaturierung, renaturiert | |
| straightened, built river | begradigter, verbauter Fluss | |
| bank protection, gravel bar, side arm | Ufersicherung, Schotterbank, Nebenarm | |
| wetland | Feuchtgebiet | |
| peat soil | Moorboden | |
| buffer strip | Gewässerrandstreifen | |

## Works and supply

| English | German | Note |
|---|---|---|
| reservoir | Speicher | "Stausee" for the lake |
| dam, weir | Talsperre, Wehr | |
| levee | Hochwasserschutzdamm | short "Damm" |
| retention polder | Retentionspolder | short "Polder" |
| well, household well | Brunnen, Hausbrunnen | |
| pipeline | Fernleitung | |
| drinking-water treatment plant | Trinkwasseraufbereitung | |
| wastewater treatment plant | Kläranlage | |
| public supply | öffentliche Wasserversorgung | |
| combined, separate sewer | Mischkanal, Trennkanal | |
| storm water | Regenwasser | |
| retention basin | Rückhaltebecken | |
| sealed area, unsealing | versiegelte Fläche, Entsiegelung | |
| soil-care programme | Bodenschonprogramm | |
| compaction | Bodenverdichtung | |
| infiltration basin | Versickerungsbecken | |
| injection well | Schluckbrunnen | |
| bank filtration | Uferfiltration | |
| desalination plant | Entsalzungsanlage | |
| torrent and avalanche protection | Wildbach- und Lawinenverbauung | |
| debris flow, avalanche, ice jam | Mure, Lawine, Eisstoß | |
| avalanche danger, danger level | Lawinengefahr, Stufe (gering, mäßig, erheblich, groß) | words of the Austrian warning services |
| recorded avalanche, official register (of avalanches) | erfasste Lawine, amtliches Verzeichnis | the simulated avalanches of the danger panel |
| new snow, wind slab, old snow, wet snow | Neuschnee, Triebschnee, Altschnee, Nassschnee | avalanche problems |
| warning region, avalanche bulletin | Warnregion, Lawinenlagebericht | |
| run-of-river, storage, pumped-storage plant | Laufkraftwerk, Speicherkraftwerk, Pumpspeicherkraftwerk | |
| capacity (MW), head, design flow | Leistung, Fallhöhe, Ausbauwassermenge | |
| station, monitoring network | Messstelle, Messnetz | |
| rain gauge, stream gauge | Niederschlagsmessstelle, Pegel | |
| boil-water notice | Abkochgebot | |
| municipality | Gemeinde | |
| water association | Wasserverband | |
| licence key | Lizenzschlüssel | the personal key that opens a release (`docs/modules/licence.md`) |
| economic output (GDP) | Wirtschaftsleistung | |
| economic model | Wirtschaftsmodell | the switch on the page New game |
| value added, lost output | Wertschöpfung, Verlust an Wertschöpfung | Not "Erzeugung", which is electricity |
| state (of Austria) | Bundesland | "Public sector" is Öffentliche Hand |
| industry (branch) | Branche | "Industrie" only for the sector that uses water |
| firm | Unternehmen | |
| against normal, against the trend | gegen normal, gegen den Trend | |
| confidence | Zuversicht | |
| insolvent, founded | insolvent, gegründet | |
| possible path | möglicher Weg | Not Prognose |
| national ticket, flat-rate ticket | Klimaticket für das ganze Land, Klimaticket | in running text about one ticket: die Karte |
| holders (of a ticket) | Karten (Personen mit Karte) | counted as cards |
| fares lost, compensation | entgangene Fahrpreise, Ausgleich | |
| known from (holders) | Herkunft | a count: gezählt; last count: letzte Zählung; adjusted count: angepasst; a range: Spanne |
| outside evidence | ohne Belege | mark of a price below every recorded price of its kind of ticket |
| ticket of a state | Klimaticket des Bundeslandes | the national one beside it: Karte für ganz Österreich |
| from the record (mark of class B) | Aus den Aufzeichnungen | a record without a model behind it |
| untested range (mark of class C) | Ungeprüfte Spanne | a value from comparable cases that no test has confirmed |
| estimate, fewer than five cases (mark) | Schätzung aus weniger als fünf Fällen | an older rule without a range |
| failed its test (mark) | Prüfung nicht bestanden | an older rule that acts all the same |
| works on motorways | Arbeiten an Autobahnen | a contract: Auftrag; maintenance: Erhaltung |
| tickets of the record | Klimatickets im Rückblick | the recorded tickets without a simulated effect |
| old yearly pass | alte Jahreskarte | |
