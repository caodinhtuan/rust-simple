#!/usr/bin/env python3
"""Compare Orders query plans in an isolated schema on a disposable PostgreSQL DB.

Requires psql and CATALOG_V2_PROFILE_DATABASE_URL. Creates 50,000 fixture orders,
then removes only its own schema. No production database should be supplied.
"""
import argparse
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--output", type=Path, required=True)
args = parser.parse_args()
output_root = Path(tempfile.gettempdir()).resolve()
output_path = args.output.expanduser().resolve()
if output_path == output_root or not output_path.is_relative_to(output_root):
    parser.error(f"--output must stay inside the temporary directory ({output_root})")
url = os.environ.get("CATALOG_V2_PROFILE_DATABASE_URL")
if not url:
    parser.error("set CATALOG_V2_PROFILE_DATABASE_URL to a disposable PostgreSQL DB")
root = Path(__file__).resolve().parents[3]
schema = f"catalog_profile_{os.getpid()}_{time.time_ns()}"
connection = urlsplit(url)
if connection.scheme not in ("postgres", "postgresql") or not connection.hostname or not connection.path.strip("/"):
    parser.error("profile URL must specify a PostgreSQL host and database")
parameters = parse_qs(connection.query)
if parameters.keys() - {"schema", "sslmode"}:
    parser.error("profile URL supports only schema and sslmode query parameters")
env = dict(os.environ, PGHOST=connection.hostname, PGPORT=str(connection.port or 5432),
           PGUSER=unquote(connection.username or ""), PGPASSWORD=unquote(connection.password or ""),
           PGDATABASE=unquote(connection.path.lstrip("/")),
           PGSSLMODE=parameters.get("sslmode", ["prefer"])[0])


def execute(statement):
    return subprocess.check_output(
        ["psql", "--no-psqlrc", "--no-password", "-At", "-v", "ON_ERROR_STOP=1", "-c", statement],
        env=env,
        text=True,
    )


def sql(statement):
    return execute(f"SET search_path={schema};" + statement)


def nodes(node):
    index = " " + node["Index Name"] if "Index Name" in node else ""
    yield node["Node Type"] + index
    for child in node.get("Plans", []):
        yield from nodes(child)


execute(f"CREATE SCHEMA {schema}")
try:
    sql((root / "apps/catalog-api/migrations/v2/0001_catalog_schema.sql").read_text())
    sql("""
        INSERT INTO customers(id,email,full_name,status)
        SELECT i,'profile-'||i||'@example.test','Customer '||i,'active'
        FROM generate_series(1,250) i;
        INSERT INTO warehouses(id,code,name,status)
        VALUES(1,'PROFILE','Profile warehouse','active');
        INSERT INTO orders(id,customer_id,warehouse_id,status,total_vnd,
                           recipient_name,phone,address_line,city,created_at)
        SELECT i,(i%250)+1,1,
               CASE i%3 WHEN 0 THEN 'confirmed' WHEN 1 THEN 'draft' ELSE 'cancelled' END,
               1000,'Recipient','0901234567','Street','City',
               to_char(timestamp '2025-01-01' + i*interval '1 second',
                       'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')
        FROM generate_series(1,50000) i;
        ANALYZE orders; ANALYZE customers; ANALYZE warehouses;
    """)
    joined = (
        " FROM orders o JOIN customers c ON c.id=o.customer_id"
        " JOIN warehouses w ON w.id=o.warehouse_id"
    )
    select = "SELECT o.*,c.full_name AS customer_name,w.name AS warehouse_name"
    sort = " ORDER BY o.created_at DESC,o.id DESC LIMIT 20"
    queries = {
        "all": select + joined + sort + " OFFSET 2000",
        "status": select + joined + " WHERE o.status='draft'" + sort + " OFFSET 2000",
        "customer": select + joined + " WHERE o.customer_id=25" + sort,
        "count": "SELECT COUNT(*)" + joined + " WHERE o.status='draft'",
    }
    report = {"fixture_orders": 50000, "offset": 2000, "before": {}, "after": {}}
    for phase in ("before", "after"):
        if phase == "after":
            sql((root / "apps/catalog-api/migrations/v2/0003_order_list_indexes.sql").read_text())
            queries["count"] = "SELECT COUNT(*) FROM orders o WHERE o.status='draft'"
        for name, query in queries.items():
            raw = sql("EXPLAIN (ANALYZE,BUFFERS,FORMAT JSON) " + query)
            plan = json.loads(raw[raw.index("["):])[0]
            report[phase][name] = plan
            print(phase, name, round(plan["Execution Time"], 3), "ms", list(nodes(plan["Plan"])))
    output_path.write_text(json.dumps(report, indent=2) + "\n")
finally:
    execute(f"DROP SCHEMA {schema} CASCADE")
