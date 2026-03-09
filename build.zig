const std = @import("std");

pub fn build(b: *std.Build) void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});

    const note_store_module = b.createModule(.{
        .root_source_file = b.path("src/note_store.zig"),
        .target = target,
        .optimize = optimize,
        .link_libc = true,
    });

    const note_store = b.addLibrary(.{
        .name = "plainpad_note_store",
        .linkage = .static,
        .root_module = note_store_module,
    });

    const app_module = b.createModule(.{
        .target = target,
        .optimize = optimize,
        .link_libc = true,
    });

    const exe = b.addExecutable(.{
        .name = "PlainPad",
        .root_module = app_module,
    });
    exe.addCSourceFile(.{
        .file = b.path("src/macos/main.m"),
        .flags = &.{"-fobjc-arc"},
    });
    exe.linkFramework("Cocoa");
    exe.linkLibrary(note_store);

    b.installArtifact(exe);

    const bundle_files = b.addWriteFiles();
    _ = bundle_files.addCopyFile(exe.getEmittedBin(), "PlainPad.app/Contents/MacOS/PlainPad");
    _ = bundle_files.addCopyFile(b.path("src/macos/Info.plist"), "PlainPad.app/Contents/Info.plist");
    _ = bundle_files.addCopyFile(b.path("src/macos/PlainPad.icns"), "PlainPad.app/Contents/Resources/PlainPad.icns");

    const bundle_install = b.addInstallDirectory(.{
        .source_dir = bundle_files.getDirectory(),
        .install_dir = .prefix,
        .install_subdir = "",
    });
    b.getInstallStep().dependOn(&bundle_install.step);

    const run_cmd = b.addRunArtifact(exe);
    if (b.args) |args| {
        run_cmd.addArgs(args);
    }

    const run_step = b.step("run", "Run the PlainPad app");
    run_step.dependOn(&run_cmd.step);

    const bundle_step = b.step("bundle", "Build the PlainPad.app bundle");
    bundle_step.dependOn(&bundle_install.step);
}
