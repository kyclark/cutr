#!/usr/bin/env bash

set -u

CSV="tests/inputs/movies1.csv"
TSV="tests/inputs/movies1.tsv"
BOOKS="tests/inputs/books.tsv"
OUT_DIR="tests/expected"

[[ ! -d "$OUT_DIR" ]] && mkdir -p "$OUT_DIR"

for FLD in 1 2 3 1-2 2-3 1-3; do
    cut -f $FLD      $TSV > "$OUT_DIR/$(basename $TSV).f${FLD}.out"
    cut -f $FLD -d , $CSV > "$OUT_DIR/$(basename $CSV).f${FLD}.dcomma.out"
done

for POS in 1 2 8 1-2 2-3 1-8; do
    cut -b $POS $TSV > "$OUT_DIR/$(basename $TSV).b${POS}.out"
    cut -b $POS $CSV > "$OUT_DIR/$(basename $CSV).b${POS}.out"
done

for POS in 1 2 8 1-2 2-3 1-8; do
    cut -c $POS $TSV > "$OUT_DIR/$(basename $TSV).c${POS}.out"
    cut -c $POS $CSV > "$OUT_DIR/$(basename $CSV).c${POS}.out"
done

echo -e "AA\nÉÉ\nSS\nJJ" > "$OUT_DIR/books.c1,1.out"

# Quotes are ordinary characters for tab-delimited input (--quotes auto)
QUOTES="tests/inputs/quotes.tsv"
for FLD in 1 2 1-3; do
    cut -f $FLD $QUOTES > "$OUT_DIR/$(basename $QUOTES).f${FLD}.out"
done

# --quotes off treats a quoted CSV field like cut does
cut -d , -f 3 tests/inputs/books.csv > "$OUT_DIR/books.csv.f3.quotes-off.out"

# Open-ended ranges
for POS in 2- -2 -2,3-; do
    cut -f $POS $TSV > "$OUT_DIR/$(basename $TSV).f${POS}.out"
    cut -b $POS $TSV > "$OUT_DIR/$(basename $TSV).b${POS}.out"
    cut -c $POS $TSV > "$OUT_DIR/$(basename $TSV).c${POS}.out"
done

# Lines without the delimiter, with and without -s
for EXT in tsv csv; do
    IN="tests/inputs/nodelim.$EXT"
    D=$'\t'; [[ $EXT == csv ]] && D=,
    for POS in 1 3; do
        cut -d "$D" -f $POS "$IN" > "$OUT_DIR/nodelim.$EXT.f$POS.out"
        cut -d "$D" -s -f $POS "$IN" > "$OUT_DIR/nodelim.$EXT.f$POS.s.out"
    done
done
