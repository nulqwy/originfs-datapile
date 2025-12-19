create table users (
    username text not null primary key
);

create table folders (
    id text not null primary key,
    owner text not null references users(username) on delete cascade on update cascade,
    parent text null references folders(id) on delete cascade,
    name text not null,
    meta_id integer not null references metas(id),
    items text not null
);

create table files (
    id text not null primary key,
    owner text not null references users(username) on delete cascade on update cascade,
    parent text null references folders(id) on delete cascade,
    name text not null,
    type text not null,
    meta_id integer not null references metas(id),
    data text not null
);

create table metas (
    id integer primary key autoincrement,
    path text not null,
    icon text not null default '',
    created real not null default (unixepoch('now', 'subsec')),
    edited real not null default (unixepoch('now', 'subsec')),
    permissions text not null default '[]',
    desktop_pos_x integer not null default 0,
    desktop_pos_y integer not null default 0
);
