#!/usr/bin/env python3
"""Own only a uniquely named schema in an explicitly configured disposable DB."""
import os
import re
import subprocess
import sys
import uuid
from urllib.parse import urlsplit, urlunsplit, parse_qsl, urlencode

url = os.environ.get('CATALOG_V2_TEST_DATABASE_URL', '')
parts = urlsplit(url)
if parts.scheme not in {'postgres', 'postgresql'} or not parts.hostname:
    raise SystemExit('Set CATALOG_V2_TEST_DATABASE_URL to a disposable PostgreSQL database')
base = urlunsplit(parts._replace(query=urlencode([(k,v) for k,v in parse_qsl(parts.query) if k != 'schema'])))
action = sys.argv[1]
schema = 'catalog_bdd_' + uuid.uuid4().hex if action == 'create' else sys.argv[2]
if not re.fullmatch(r'catalog_bdd_[a-f0-9]{32}', schema):
    raise SystemExit('Refusing schema not owned by BDD')
if action not in {'create', 'drop'}:
    raise SystemExit('Expected create or drop')
sql = f'CREATE SCHEMA {schema}' if action == 'create' else f'DROP SCHEMA {schema} CASCADE'
result = subprocess.run(['psql', '-d', base, '-X', '-q', '-v', 'ON_ERROR_STOP=1', '-c', sql], env={**os.environ, 'PGDATABASE': base}, capture_output=True, text=True)
if result.returncode:
    raise SystemExit('BDD PostgreSQL schema operation failed; verify disposable DB availability and permissions')
if action == 'create':
    print(schema)
