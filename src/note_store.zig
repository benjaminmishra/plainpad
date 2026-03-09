const std = @import("std");

pub const NPBuffer = extern struct {
    ptr: ?[*]u8,
    len: usize,
    ok: bool,
};

fn makeOwnedBuffer(bytes: []const u8) NPBuffer {
    const allocation_size = if (bytes.len == 0) 1 else bytes.len;
    const raw_ptr = std.c.malloc(allocation_size) orelse return .{
        .ptr = null,
        .len = 0,
        .ok = false,
    };

    const ptr: [*]u8 = @ptrCast(raw_ptr);
    if (bytes.len > 0) {
        @memcpy(ptr[0..bytes.len], bytes);
    }

    return .{
        .ptr = ptr,
        .len = bytes.len,
        .ok = true,
    };
}

fn homeDir() ?[]const u8 {
    const raw = std.posix.getenv("HOME") orelse return null;
    return std.mem.sliceTo(raw, 0);
}

fn defaultNotePathInto(buffer: []u8) ![]const u8 {
    const home = homeDir() orelse return error.MissingHomeDirectory;
    return std.fmt.bufPrint(
        buffer,
        "{s}/Library/Application Support/PlainPad/default-note.txt",
        .{home},
    );
}

fn ensureParentDirForPath(path: []const u8) !void {
    const parent = std.fs.path.dirname(path) orelse return error.InvalidPath;
    try std.fs.cwd().makePath(parent);
}

fn writeText(path: []const u8, text: []const u8) !void {
    try ensureParentDirForPath(path);
    const file = try std.fs.cwd().createFile(path, .{ .truncate = true });
    defer file.close();
    try file.writeAll(text);
}

export fn np_default_note_path() NPBuffer {
    var path_buffer: [std.fs.max_path_bytes]u8 = undefined;
    const path = defaultNotePathInto(&path_buffer) catch return .{
        .ptr = null,
        .len = 0,
        .ok = false,
    };
    return makeOwnedBuffer(path);
}

export fn np_load_note(path_ptr: [*]const u8, path_len: usize) NPBuffer {
    const path = path_ptr[0..path_len];
    const file = std.fs.cwd().openFile(path, .{}) catch return .{
        .ptr = null,
        .len = 0,
        .ok = false,
    };
    defer file.close();

    const stat = file.stat() catch return .{
        .ptr = null,
        .len = 0,
        .ok = false,
    };

    const max_size = stat.size;
    const raw_ptr = std.c.malloc(if (max_size == 0) 1 else max_size) orelse return .{
        .ptr = null,
        .len = 0,
        .ok = false,
    };
    const ptr: [*]u8 = @ptrCast(raw_ptr);

    const buffer = ptr[0..max_size];
    const bytes_read = file.readAll(buffer) catch {
        std.c.free(raw_ptr);
        return .{
            .ptr = null,
            .len = 0,
            .ok = false,
        };
    };

    return .{
        .ptr = ptr,
        .len = bytes_read,
        .ok = true,
    };
}

export fn np_save_note(
    path_ptr: [*]const u8,
    path_len: usize,
    text_ptr: [*]const u8,
    text_len: usize,
) bool {
    const path = path_ptr[0..path_len];
    const text = text_ptr[0..text_len];
    writeText(path, text) catch return false;
    return true;
}

export fn np_reset_default_note() bool {
    var path_buffer: [std.fs.max_path_bytes]u8 = undefined;
    const path = defaultNotePathInto(&path_buffer) catch return false;
    writeText(path, "") catch return false;
    return true;
}

export fn np_free(ptr: ?*anyopaque) void {
    if (ptr) |non_null| {
        std.c.free(non_null);
    }
}
