"""Downloads the HadCRUT5 global annual mean temperature and writes regions/common/gmt_observed.csv.

HadCRUT.5.2.0.0 analysis, ensemble mean, global (Morice et al. 2021, JGR Atmospheres 126,
e2019JD032361), Met Office Hadley Centre. Licence: Open Government Licence v3 with the
acknowledgement written into the header of the output file (terms page
https://hadleyserver.metoffice.gov.uk/hadcrut5/terms_and_conditions.html). The anomaly is shifted
so that the mean of 1850-1900 is zero (AR6 reference period), the baseline of the FaIR output of the
game; the current, incomplete year is dropped.

Usage: uv run --project pipeline python -I pipeline/hadcrut_download.py OUT.csv [--version 5.2.0.0]
"""

import argparse
import datetime
import pathlib
import urllib.request

URL = "https://www.metoffice.gov.uk/hadobs/hadcrut5/data/HadCRUT.{v}/analysis/diagnostics/HadCRUT.{v}.analysis.summary_series.global.annual.csv"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--version", default="5.2.0.0")
    args = parser.parse_args()
    today = datetime.date.today()
    with urllib.request.urlopen(URL.format(v=args.version), timeout=60) as response:
        lines = response.read().decode().splitlines()[1:]
    anomaly = {int(row.split(",")[0]): float(row.split(",")[1]) for row in lines if row.strip()}
    anomaly = {y: v for y, v in anomaly.items() if y < today.year}
    base = sum(anomaly[y] for y in range(1850, 1901)) / 51
    header = [
        f"# Observed global mean surface temperature anomaly, annual, HadCRUT.{args.version} analysis (ensemble mean, global, 1961-1990 baseline shifted to 1850-1900).",
        f"# Source: Met Office Hadley Centre, https://www.metoffice.gov.uk/hadobs/hadcrut5/ , downloaded {today} (HadCRUT.{args.version}.analysis.summary_series.global.annual.csv).",
        f"# HadCRUT.{args.version} data were obtained from http://www.metoffice.gov.uk/hadobs/hadcrut5 on {today} and are (c) British Crown Copyright, Met Office {today.year}, provided under an Open Government License, http://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/",
        "# Morice et al. 2021, J. Geophys. Res. Atmos. 126, e2019JD032361. The current year is partial and omitted. Anomaly shifted so that the 1850-1900 mean is zero (AR6 reference).",
        "year,anomaly_k",
    ]
    args.out.write_text("\n".join(header + [f"{y},{anomaly[y] - base:.4f}" for y in sorted(anomaly)]) + "\n")
    print(f"{len(anomaly)} years to {max(anomaly)}, 1850-1900 offset {base:.4f} K, written to {args.out}")


if __name__ == "__main__":
    main()
