"""Dump the first sheet of an .xls to UTF-8 CSV (stdlib csv + xlrd). Usage: xls_dump.py IN.xls OUT.csv"""
import csv, sys
import xlrd
wb = xlrd.open_workbook(sys.argv[1])
for si, sh in enumerate(wb.sheets()):
    print(si, sh.name, sh.nrows, sh.ncols)
sh = wb.sheet_by_index(0)
with open(sys.argv[2], 'w', newline='', encoding='utf-8') as f:
    w = csv.writer(f)
    for r in range(sh.nrows):
        w.writerow([sh.cell_value(r, c) for c in range(sh.ncols)])
