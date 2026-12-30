#!/bin/bash
export OMP_NUM_THREADS=3 OPENBLAS_NUM_THREADS=3 MKL_NUM_THREADS=3
cd /home/ruzickal/Code/Privat/upstream-transport; exec nice -n 10 uv run --project pipeline --with scikit-learn python -I -c 'import sys,runpy; p="data/logs/flood-peaks-5/s"; sys.path.insert(0,p); sys.argv=sys.argv[1:]; runpy.run_path(p+"/"+sys.argv[0],run_name="__main__")' "$@"
