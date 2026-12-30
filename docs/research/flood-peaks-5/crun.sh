#!/bin/bash
# crun.sh NAME [options]: country run of the game's present form (number 94) of round 5: env LATE (table of the late ground), daily fields of the units kept; env FO (forcing), UD, F, HB, DON
cd /home/ruzickal/Code/Privat/upstream-transport; P=data/processed/austria; O=data/logs/flood-peaks-5/runs/$1; shift; mkdir -p $O; export RAYON_NUM_THREADS=3
GL="--glaciers $P/glaciers/inventory-1969-surface-balance-1998/units-50/glacier-bands.csv --glacier-donor oetztaler-ache-tumpen"
while [ "$(cut -d. -f1 /proc/loadavg)" -ge 24 ] || [ "$(awk '/MemAvailable/{print int($2/1e6)}' /proc/meminfo)" -lt 12 ]; do sleep 10; done
nice -n 10 ${CLI:-target/release/upstream-cli} country run $P/units-50 --forcing ${FO:-$P/units-50/forcing} --latitude-raster $P/grid/dem_lat.bin --lithology $P/grid/lithology \
 --karst-table regions/austria/lithology_karst.csv --donors ${DON:-$P/donors.csv} --percolation-table regions/austria/lithology_percolation.csv \
 --river-leakage regions/common/groundwater.toml --hourly regions/austria/rain_cascade.toml --channel-routing-km2 1 --local-store 1 \
 --aquifer-table regions/austria/lithology_aquifer.csv --unit-donors ${UD:-$P/units-50/unit_donors.csv} --boundaries $P/boundaries/boundaries.csv \
 --gauges $P/gauges.csv --periods 1963-1992,1993-2023 --area-tolerance 0.2 $GL --local-store-exponent 0.34 --height-bands ${HB:-$P/peaks/height_bands.csv} \
 ${LATE:+--late-ground $LATE} --waterbodies $P/waterbodies/waterbodies.csv --diversions $P/supply/diversions.csv --precipitation-factors ${F:-regions/austria/params/regional/precipitation-peaks-austria.csv} "$@" --out $O --unit-days-out $O/days > $O/log.txt 2>&1
echo "rc=$?"
