// db.mjs: one connection to one database, spoken to over stdin and stdout,
// one JSON message for each line.
//   {id, op: "open", kind, host, port, database, user, password, tls, anyCertificate, readOnly, file}
//   {id, op: "tree"}  {id, op: "run", text, limit}
// The answer has the same id, and "error" when it did not work.
import { createInterface } from "node:readline";

const WRITES = /\b(insert|update|delete|merge|drop|create|alter|truncate|grant|revoke|into|call|exec|execute|set|begin|declare)\b/i;

// For servers without a session that cannot write.
function refuseWrites(text) {
  // In one go from left to right: a comment sign in a string is no comment.
  const plain = text.replace(/'(?:[^']|'')*'|"[^"]*"|\[[^\]]*\]|--.*|\/\*[\s\S]*?\*\//g, (m) => (/^['"[]/.test(m) ? "x" : " "));
  if (!/^\s*(select|with|explain|show|describe)\b/i.test(plain) || WRITES.test(plain)) {
    throw new Error("This connection is read-only. It only runs statements that read.");
  }
}

function cell(v) {
  if (v === null || v === undefined) return null;
  if (typeof v === "string") return v;
  if (v instanceof Date) return v.toISOString();
  if (v instanceof Uint8Array) return `0x${Buffer.from(v.subarray(0, 64)).toString("hex")}${v.length > 64 ? "…" : ""}`;
  if (typeof v === "object") return JSON.stringify(v, (_, x) => (typeof x === "bigint" ? String(x) : x));
  return String(v);
}

const table = (columns, rows, limit) => ({
  columns,
  rows: rows.slice(0, limit).map((r) => r.map(cell)),
  more: rows.length > limit,
});
const changed = (n, text) => ({
  columns: [],
  rows: [],
  note: n >= 0 && /\b(insert|update|delete|merge|replace|copy)\b/i.test(text) ? `${n} row${n === 1 ? "" : "s"} changed` : "Done",
});

// Rows of [schema, table, view?, column, type, key?] become a tree.
function tree(rows) {
  const groups = new Map();
  for (const [schema, name, view, column, type, key] of rows) {
    if (!groups.has(schema)) groups.set(schema, new Map());
    const items = groups.get(schema);
    if (!items.has(name)) items.set(name, { name, kind: view ? "view" : "table", columns: [] });
    if (column) items.get(name).columns.push({ name: column, type: String(type).toLowerCase(), key: Boolean(key) });
  }
  return { groups: [...groups].map(([name, items]) => ({ name, items: [...items.values()] })) };
}

const open = {
  async postgresql(o) {
    const { default: pg } = await import("pg");
    const raw = { getTypeParser: () => (v) => v };
    const c = new pg.Client({
      host: o.host, port: o.port || 5432, database: o.database || o.user, user: o.user, password: o.password,
      ssl: o.tls ? { rejectUnauthorized: !o.anyCertificate } : false,
      connectionTimeoutMillis: 15000, application_name: "Daedalus", types: raw,
      options: o.readOnly ? "-c default_transaction_read_only=on" : undefined,
    });
    c.on("error", gone);
    await c.connect();
    const ask = (text) => c.query({ text, rowMode: "array" });
    return {
      version: (await ask("show server_version")).rows[0][0],
      tree: async () => tree((await ask(`
        select n.nspname, c.relname, case when c.relkind in ('v','m') then 'v' end, a.attname, format_type(a.atttypid, a.atttypmod),
               (select 'k' from pg_index i where i.indrelid = c.oid and i.indisprimary and a.attnum = any(i.indkey))
        from pg_class c join pg_namespace n on n.oid = c.relnamespace
        left join pg_attribute a on a.attrelid = c.oid and a.attnum > 0 and not a.attisdropped
        where c.relkind in ('r','v','m','p','f') and n.nspname not in ('pg_catalog','information_schema') and n.nspname not like 'pg\\_%'
        order by n.nspname = 'public' desc, 1, 2, a.attnum`)).rows),
      async run(text, limit) {
        // Only as many rows as are shown leave the server.
        const q = new pg.Query({ text, rowMode: "array", rows: limit + 1, types: raw });
        // The driver would go on to read all rows, and after an error with a
        // limit it would wait for ever: the server wants one "sync" each time.
        let synced = false;
        const sync = (connection) => {
          if (!synced) connection.sync();
          synced = true;
        };
        q.handlePortalSuspended = sync;
        const [complete, failed] = [q.handleCommandComplete, q.handleError];
        q.handleCommandComplete = function (...a) {
          synced = true;
          complete.apply(this, a);
        };
        q.handleError = function (e, connection) {
          sync(connection);
          failed.call(this, e, connection);
        };
        const r = await new Promise((yes, no) => {
          q.callback = (e, r) => (e ? no(e) : yes(r));
          c.query(q);
        });
        return r.fields.length ? table(r.fields.map((f) => f.name), r.rows, limit) : changed(r.rowCount, text);
      },
    };
  },

  async mysql(o) {
    const { default: mysql } = await import("mysql2/promise");
    const c = await mysql.createConnection({
      host: o.host, port: o.port || 3306, database: o.database || undefined, user: o.user, password: o.password,
      ssl: o.tls ? { rejectUnauthorized: !o.anyCertificate } : undefined,
      // On this computer nobody sits in between.
      allowPublicKeyRetrieval: /^(localhost|127\.|::1)/.test(o.host),
      connectTimeout: 15000, rowsAsArray: true, dateStrings: true, supportBigNumbers: true, bigNumberStrings: true,
    });
    c.on("error", gone);
    if (o.readOnly) await c.query("set session transaction read only");
    const [[[version]]] = await c.query("select version()");
    return {
      version,
      tree: async () => tree((await c.query(`
        select c.table_schema, c.table_name, if(t.table_type like '%VIEW', 'v', null), c.column_name, c.column_type, if(c.column_key = 'PRI', 'k', null)
        from information_schema.columns c join information_schema.tables t using (table_schema, table_name)
        where c.table_schema not in ('mysql','sys','performance_schema','information_schema')
        order by c.table_schema = database() desc, 1, 2, c.ordinal_position`))[0]),
      async run(text, limit) {
        await c.query(`set session sql_select_limit = ${limit + 1}`);
        const [rows, fields] = await c.query(text);
        return fields ? table(fields.map((f) => f.name), rows, limit) : changed(rows.affectedRows, text);
      },
    };
  },

  async sqlite(o) {
    const { DatabaseSync } = await import("node:sqlite");
    const { existsSync } = await import("node:fs");
    if (!existsSync(o.file)) throw new Error(`There is no file ${o.file}`);
    const d = new DatabaseSync(o.file, { readOnly: Boolean(o.readOnly), timeout: 5000 });
    const all = (text, ...a) => {
      const s = d.prepare(text);
      s.setReturnArrays(true);
      return s.all(...a);
    };
    return {
      version: all("select sqlite_version()")[0][0],
      tree: () => tree(all(`
        select 'main', m.name, case m.type when 'view' then 'v' end, c.name, c.type, c.pk
        from sqlite_master m, pragma_table_info(m.name) c
        where m.type in ('table','view') and m.name not like 'sqlite\\_%' escape '\\' order by m.name, c.cid`)),
      run(text, limit) {
        const s = d.prepare(text);
        s.setReturnArrays(true);
        s.setReadBigInts(true);
        const columns = s.columns().map((c) => c.name);
        if (!columns.length) return changed(Number(s.run().changes), text);
        const rows = [];
        for (const r of s.iterate()) if (rows.push(r) > limit) break;
        return table(columns, rows, limit);
      },
    };
  },

  async sqlserver(o) {
    const { default: sql } = await import("mssql");
    const c = await new sql.ConnectionPool({
      server: o.host, port: o.port || 1433, database: o.database || undefined, user: o.user, password: o.password,
      options: { encrypt: Boolean(o.tls), trustServerCertificate: Boolean(o.anyCertificate), readOnlyIntent: Boolean(o.readOnly), appName: "Daedalus" },
      connectionTimeout: 30000, requestTimeout: 0, arrayRowMode: true, pool: { min: 1, max: 1 },
    }).connect();
    c.on("error", gone);
    const ask = async (text) => (await c.request().query(text)).recordset;
    return {
      version: (await ask("select cast(serverproperty('ProductVersion') as varchar(40))"))[0][0],
      tree: async () => tree(await ask(`
        select s.name, o.name, case o.type when 'V' then 'v' end, c.name, t.name,
               (select max('k') from sys.index_columns ic join sys.indexes i on i.object_id = ic.object_id and i.index_id = ic.index_id
                where i.is_primary_key = 1 and ic.object_id = o.object_id and ic.column_id = c.column_id)
        from sys.objects o join sys.schemas s on s.schema_id = o.schema_id join sys.columns c on c.object_id = o.object_id
        join sys.types t on t.user_type_id = c.user_type_id where o.type in ('U','V') order by s.name, o.name, c.column_id`)),
      run(text, limit) {
        if (o.readOnly) refuseWrites(text);
        return new Promise((yes, no) => {
          const r = c.request();
          r.stream = true;
          let columns;
          const rows = [];
          r.on("recordset", (f) => (columns ??= (Array.isArray(f) ? f : Object.values(f)).map((x) => x.name)));
          r.on("row", (x) => {
            if (rows.length <= limit && rows.push(x) > limit) r.cancel();
          });
          r.on("error", (e) => (rows.length > limit ? null : no(e)));
          r.on("done", (e) => yes(columns ? table(columns, rows, limit) : changed(e.rowsAffected?.[0], text)));
          r.query(text);
        });
      },
    };
  },

  async oracle(o) {
    const { default: ora } = await import("oracledb");
    ora.fetchAsString = [ora.DATE, ora.NUMBER, ora.CLOB];
    const c = await ora.getConnection({
      user: o.user, password: o.password,
      connectString: `${o.tls ? "tcps" : "tcp"}://${o.host}:${o.port || 1521}/${o.database || "FREEPDB1"}`,
      ...(o.anyCertificate ? { sslServerDNMatch: false } : {}),
    });
    return {
      version: c.oracleServerVersionString,
      tree: async () => tree((await c.execute(`
        select user, c.table_name, (select 'v' from user_views v where v.view_name = c.table_name), c.column_name, c.data_type,
               (select max('k') from user_cons_columns k join user_constraints u on u.constraint_name = k.constraint_name
                where u.constraint_type = 'P' and k.table_name = c.table_name and k.column_name = c.column_name)
        from user_tab_columns c order by c.table_name, c.column_id`)).rows),
      async run(text, limit) {
        if (o.readOnly) refuseWrites(text);
        const r = await c.execute(text, [], { maxRows: limit + 1, autoCommit: true });
        return r.metaData ? table(r.metaData.map((m) => m.name), r.rows, limit) : changed(r.rowsAffected, text);
      },
    };
  },

  async mongodb(o) {
    const { MongoClient, ObjectId, Long, Decimal128 } = await import("mongodb");
    const vm = await import("node:vm");
    const auth = o.user ? `${encodeURIComponent(o.user)}:${encodeURIComponent(o.password ?? "")}@` : "";
    // Cloud addresses have no port and are looked up by name.
    const url = o.srv ? `mongodb+srv://${auth}${o.host}/` : `mongodb://${auth}${o.host}:${o.port || 27017}/`;
    const c = new MongoClient(url, {
      serverSelectionTimeoutMS: 15000, appName: "Daedalus", promoteLongs: false,
      ...(o.tls ? { tls: true, tlsAllowInvalidCertificates: Boolean(o.anyCertificate) } : {}),
    });
    await c.connect();
    const db = c.db(o.database || "test");
    const READS = ["find", "findOne", "aggregate", "countDocuments", "estimatedDocumentCount", "distinct", "indexes", "listIndexes"];
    const collection = (name) =>
      new Proxy(db.collection(name), {
        get(t, k) {
          const v = t[k];
          if (typeof v !== "function") return v;
          return (...a) => {
            const writes = !READS.includes(k) || (k === "aggregate" && /"\$(out|merge)"/.test(JSON.stringify(a)));
            if (o.readOnly && writes) throw new Error("This connection is read-only. It only runs commands that read.");
            // As in the shell, the second argument of find is what to show.
            if (/^find(One)?$/.test(k) && a[1] && !a[1].projection) a[1] = { projection: a[1] };
            return v.apply(t, a);
          };
        },
      });
    const shell = new Proxy({}, {
      get: (_, k) => {
        if (k === "getCollection") return collection;
        if (k === "getCollectionNames") return async () => (await db.listCollections().toArray()).map((x) => ({ name: x.name }));
        if (k === "runCommand" || k === "command") {
          if (o.readOnly) throw new Error("This connection is read-only. It only runs commands that read.");
          return (x) => db.command(x);
        }
        return typeof k === "string" ? collection(k) : undefined;
      },
    });
    const context = vm.createContext({
      db: shell, ObjectId: (x) => new ObjectId(x), ISODate: (x) => (x ? new Date(x) : new Date()),
      NumberLong: (x) => Long.fromString(String(x)), NumberDecimal: (x) => Decimal128.fromString(String(x)),
    });
    return {
      version: (await db.admin().serverInfo().catch(() => ({ version: "" }))).version,
      async tree() {
        const items = [];
        for (const x of (await db.listCollections().toArray()).slice(0, 500)) {
          // Without a schema, a few documents tell which fields there are.
          const fields = new Map();
          if (items.length < 100) {
            for (const d of await db.collection(x.name).find().limit(5).toArray()) {
              for (const [k, v] of Object.entries(d)) if (!fields.has(k)) fields.set(k, v === null ? "null" : (v?._bsontype ?? (Array.isArray(v) ? "array" : v instanceof Date ? "date" : typeof v)));
            }
          }
          const columns = [...fields].map(([name, type]) => ({ name, type, key: name === "_id" }));
          items.push({ name: x.name, kind: x.type === "view" ? "view" : "collection", columns });
        }
        items.sort((a, b) => a.name.localeCompare(b.name));
        return { groups: [{ name: db.databaseName, items }] };
      },
      async run(text, limit) {
        let r = await vm.runInContext(text, context, { timeout: 10000 });
        if (typeof r?.toArray === "function") {
          const list = [];
          for await (const d of r) if (list.push(d) > limit) break;
          await r.close();
          r = list;
        }
        if (Array.isArray(r) && r.some((d) => typeof d !== "object" || d === null)) r = r.map((value) => ({ value }));
        const docs = Array.isArray(r) ? r : [r !== null && typeof r === "object" ? r : { result: r }];
        const columns = [...new Set(docs.slice(0, limit).flatMap((d) => Object.keys(d)))];
        const one = (v) => (v?._bsontype ? v.toString() : v);
        return table(columns, docs.map((d) => columns.map((k) => one(d[k]))), limit);
      },
    };
  },

  async redis(o) {
    const { createClient } = await import("redis");
    const c = createClient({
      username: o.user || undefined, password: o.password || undefined, database: Number(o.database || 0),
      socket: { host: o.host, port: o.port || 6379, connectTimeout: 15000, reconnectStrategy: false, ...(o.tls ? { tls: true, rejectUnauthorized: !o.anyCertificate } : {}) },
    });
    let ready = false;
    c.on("error", (e) => ready && gone(e));
    await c.connect();
    ready = true;
    const info = await c.sendCommand(["INFO", "server"]);
    return {
      version: /redis_version:(\S+)/.exec(info)?.[1] ?? "",
      async tree() {
        const keys = [];
        let at = "0";
        do {
          const [next, found] = await c.sendCommand(["SCAN", at, "COUNT", "500"]);
          keys.push(...found);
          at = next;
        } while (at !== "0" && keys.length < 1000);
        const list = [...new Set(keys)].sort().slice(0, 1000);
        const types = await Promise.all(list.map((k) => c.sendCommand(["TYPE", k])));
        const items = list.map((name, i) => ({ name, kind: "key", type: types[i], columns: [] }));
        return { groups: [{ name: `Database ${o.database || 0}`, items }], more: at !== "0" };
      },
      async run(text, limit) {
        const words = [...text.matchAll(/"((?:[^"\\]|\\.)*)"|'([^']*)'|(\S+)/g)].map((m) =>
          m[1] !== undefined ? m[1].replace(/\\(.)/g, (_, x) => ({ n: "\n", t: "\t" })[x] ?? x) : (m[2] ?? m[3]));
        if (/^(subscribe|psubscribe|ssubscribe|monitor)$/i.test(words[0])) throw new Error("This command never ends, so it cannot run here.");
        if (o.readOnly) {
          const [about] = await c.sendCommand(["COMMAND", "INFO", words[0]]);
          const flags = about ? about[2].map(String) : [];
          if (!flags.includes("readonly") && !/^(ping|info|dbsize|type|ttl)$/i.test(words[0])) throw new Error("This connection is read-only. It only runs commands that read.");
        }
        const r = await c.sendCommand(words);
        if (Array.isArray(r)) {
          const pairs = /^(hgetall|config)$/i.test(words[0]);
          const rows = pairs ? Array.from({ length: r.length / 2 }, (_, i) => [r[2 * i], r[2 * i + 1]]) : r.map((v, i) => [String(i + 1), v]);
          return table(pairs ? ["field", "value"] : ["#", "value"], rows, limit);
        }
        if (r !== null && typeof r === "object") return table(["field", "value"], Object.entries(r), limit);
        return table(["value"], [[r]], limit);
      },
    };
  },
};

function gone(e) {
  console.error(`The connection was lost: ${e?.message ?? e}`);
  process.exit(1);
}

function why(e) {
  if (/caching_sha2|public key/i.test(e?.message)) return "The server wants an encrypted connection for this user. Turn on “Encrypt the connection” and try again.";
  const inner = e?.errors?.[0]?.message ?? e?.cause?.message;
  const parts = [e?.message || inner || e?.code || String(e), e?.detail, e?.hint];
  return parts.filter(Boolean).join("\n");
}

let db;
// One after the other, in the order they came.
for await (const line of createInterface({ input: process.stdin })) {
  if (!line.trim()) continue;
  const m = JSON.parse(line);
  const start = performance.now();
  let answer;
  try {
    if (m.op === "open") {
      db = await open[m.kind](m);
      answer = { version: String(db.version ?? "") };
    } else if (!db) throw new Error("There is no connection.");
    else answer = await (m.op === "tree" ? db.tree() : db.run(m.text, m.limit || 500));
  } catch (e) {
    answer = { error: why(e) };
  }
  process.stdout.write(`${JSON.stringify({ id: m.id, ms: Math.round(performance.now() - start), ...answer })}\n`);
}
process.exit(0);
