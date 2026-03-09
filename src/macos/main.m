#import <Cocoa/Cocoa.h>

typedef struct {
    unsigned char *ptr;
    unsigned long len;
    _Bool ok;
} NPBuffer;

extern NPBuffer np_default_note_path(void);
extern NPBuffer np_load_note(const unsigned char *path_ptr, unsigned long path_len);
extern _Bool np_save_note(const unsigned char *path_ptr, unsigned long path_len, const unsigned char *text_ptr, unsigned long text_len);
extern _Bool np_reset_default_note(void);
extern void np_free(void *ptr);

typedef NS_ENUM(NSInteger, PPThemeMode) {
    PPThemeModeSystem = 0,
    PPThemeModeLight = 1,
    PPThemeModeDark = 2,
};

static NSString *const PPThemePreferenceKey = @"theme_preference";

@interface AppDelegate : NSObject <NSApplicationDelegate, NSWindowDelegate, NSTextViewDelegate>
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) NSTextView *textView;
@property(nonatomic, copy) NSString *currentPath;
@property(nonatomic, copy) NSString *pendingInitialPath;
@property(nonatomic, assign) BOOL dirty;
@property(nonatomic, assign) PPThemeMode themeMode;
@end

@interface AppDelegate ()
- (BOOL)promptForSavePathAndSave;
- (void)applyTheme;
- (void)refreshThemeMenuState;
@end

@implementation AppDelegate

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    (void)notification;
    self.themeMode = [self storedThemeMode];
    [self createMenu];
    [self createWindow];
    [self loadInitialNote];
    [self applyTheme];
    [self consumePendingInitialPathIfNeeded];
}

- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)sender {
    (void)sender;
    return YES;
}

- (void)windowWillClose:(NSNotification *)notification {
    (void)notification;
    [self saveCurrentDocumentIfPossible];
}

- (void)textDidChange:(NSNotification *)notification {
    (void)notification;
    self.dirty = YES;
    [self updateWindowTitle];
    [self saveCurrentDocumentIfPossible];
}

- (void)createMenu {
    NSMenu *menubar = [[NSMenu alloc] init];
    NSMenuItem *appMenuItem = [[NSMenuItem alloc] init];
    [menubar addItem:appMenuItem];
    [NSApp setMainMenu:menubar];

    NSMenu *appMenu = [[NSMenu alloc] initWithTitle:@"PlainPad"];
    NSString *appName = @"PlainPad";
    NSMenuItem *quitItem = [[NSMenuItem alloc] initWithTitle:[NSString stringWithFormat:@"Quit %@", appName]
                                                      action:@selector(terminate:)
                                               keyEquivalent:@"q"];
    [appMenu addItem:quitItem];
    [appMenuItem setSubmenu:appMenu];

    NSMenuItem *fileMenuItem = [[NSMenuItem alloc] init];
    [menubar addItem:fileMenuItem];
    NSMenu *fileMenu = [[NSMenu alloc] initWithTitle:@"File"];
    [fileMenu addItem:[[NSMenuItem alloc] initWithTitle:@"New"
                                                 action:@selector(newDocument:)
                                          keyEquivalent:@"n"]];
    [fileMenu addItem:[[NSMenuItem alloc] initWithTitle:@"Open..."
                                                 action:@selector(openDocument:)
                                          keyEquivalent:@"o"]];
    [fileMenu addItem:[[NSMenuItem alloc] initWithTitle:@"Save"
                                                 action:@selector(saveDocument:)
                                          keyEquivalent:@"s"]];
    [fileMenu addItem:[[NSMenuItem alloc] initWithTitle:@"Save As..."
                                                 action:@selector(saveDocumentAs:)
                                          keyEquivalent:@"S"]];
    [fileMenuItem setSubmenu:fileMenu];

    NSMenuItem *viewMenuItem = [[NSMenuItem alloc] init];
    [menubar addItem:viewMenuItem];
    NSMenu *viewMenu = [[NSMenu alloc] initWithTitle:@"View"];

    NSMenu *themeMenu = [[NSMenu alloc] initWithTitle:@"Theme"];
    NSMenuItem *themeRootItem = [[NSMenuItem alloc] initWithTitle:@"Theme"
                                                           action:nil
                                                    keyEquivalent:@""];

    NSMenuItem *systemItem = [[NSMenuItem alloc] initWithTitle:@"System"
                                                        action:@selector(setThemeSystem:)
                                                 keyEquivalent:@"0"];
    systemItem.target = self;
    systemItem.tag = PPThemeModeSystem;
    [themeMenu addItem:systemItem];

    NSMenuItem *lightItem = [[NSMenuItem alloc] initWithTitle:@"Light"
                                                       action:@selector(setThemeLight:)
                                                keyEquivalent:@"1"];
    lightItem.target = self;
    lightItem.tag = PPThemeModeLight;
    [themeMenu addItem:lightItem];

    NSMenuItem *darkItem = [[NSMenuItem alloc] initWithTitle:@"Dark"
                                                      action:@selector(setThemeDark:)
                                               keyEquivalent:@"2"];
    darkItem.target = self;
    darkItem.tag = PPThemeModeDark;
    [themeMenu addItem:darkItem];

    [viewMenu addItem:themeRootItem];
    [viewMenu setSubmenu:themeMenu forItem:themeRootItem];
    [viewMenuItem setSubmenu:viewMenu];
    [self refreshThemeMenuState];
}

- (void)createWindow {
    NSRect frame = NSMakeRect(0, 0, 860, 620);
    NSUInteger styleMask = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskResizable | NSWindowStyleMaskMiniaturizable;
    self.window = [[NSWindow alloc] initWithContentRect:frame
                                              styleMask:styleMask
                                                backing:NSBackingStoreBuffered
                                                  defer:NO];
    self.window.delegate = self;
    [self.window center];
    [self.window setReleasedWhenClosed:NO];

    NSScrollView *scrollView = [[NSScrollView alloc] initWithFrame:frame];
    scrollView.hasVerticalScroller = YES;
    scrollView.hasHorizontalScroller = NO;
    scrollView.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    scrollView.borderType = NSNoBorder;

    NSTextView *textView = [[NSTextView alloc] initWithFrame:frame];
    textView.minSize = NSMakeSize(0.0, frame.size.height);
    textView.maxSize = NSMakeSize(FLT_MAX, FLT_MAX);
    textView.verticallyResizable = YES;
    textView.horizontallyResizable = NO;
    textView.autoresizingMask = NSViewWidthSizable;
    textView.richText = NO;
    textView.usesFindPanel = YES;
    textView.allowsUndo = YES;
    textView.font = [NSFont monospacedSystemFontOfSize:15.0 weight:NSFontWeightRegular];
    textView.textContainer.containerSize = NSMakeSize(frame.size.width, FLT_MAX);
    textView.textContainer.widthTracksTextView = YES;
    textView.delegate = self;
    self.textView = textView;

    scrollView.documentView = textView;
    self.window.contentView = scrollView;
    [self.window makeKeyAndOrderFront:nil];
}

- (void)loadInitialNote {
    NPBuffer defaultPathBuffer = np_default_note_path();
    if (!defaultPathBuffer.ok) {
        self.currentPath = nil;
        [self updateWindowTitle];
        return;
    }

    NSString *defaultPath = [[NSString alloc] initWithBytes:defaultPathBuffer.ptr
                                                     length:defaultPathBuffer.len
                                                   encoding:NSUTF8StringEncoding];
    np_free(defaultPathBuffer.ptr);

    self.currentPath = defaultPath;
    if (![[NSFileManager defaultManager] fileExistsAtPath:defaultPath]) {
        (void)np_reset_default_note();
        self.textView.string = @"";
        self.dirty = NO;
        [self updateWindowTitle];
        return;
    }

    [self loadTextFromPath:defaultPath];
}

- (void)loadTextFromPath:(NSString *)path {
    NSData *pathData = [path dataUsingEncoding:NSUTF8StringEncoding];
    NPBuffer noteBuffer = np_load_note(pathData.bytes, pathData.length);
    if (!noteBuffer.ok) {
        NSBeep();
        return;
    }

    NSString *content = [[NSString alloc] initWithBytes:noteBuffer.ptr
                                                 length:noteBuffer.len
                                               encoding:NSUTF8StringEncoding];
    np_free(noteBuffer.ptr);

    self.currentPath = path;
    self.textView.string = content ?: @"";
    self.dirty = NO;
    [self updateWindowTitle];
}

- (BOOL)loadUserSelectedPath:(NSString *)path {
    if (path.length == 0) {
        return NO;
    }

    BOOL isDirectory = NO;
    BOOL exists = [[NSFileManager defaultManager] fileExistsAtPath:path isDirectory:&isDirectory];
    if (!exists || isDirectory) {
        NSBeep();
        return NO;
    }

    [self loadTextFromPath:path];
    return YES;
}

- (void)consumePendingInitialPathIfNeeded {
    if (self.pendingInitialPath.length > 0) {
        NSString *path = self.pendingInitialPath;
        self.pendingInitialPath = nil;
        [self loadUserSelectedPath:path];
    }
}

- (void)updateWindowTitle {
    NSString *name = self.currentPath.lastPathComponent ?: @"Untitled";
    self.window.title = self.dirty ? [name stringByAppendingString:@" *"] : name;
}

- (PPThemeMode)storedThemeMode {
    NSInteger rawValue = [[NSUserDefaults standardUserDefaults] integerForKey:PPThemePreferenceKey];
    switch (rawValue) {
        case PPThemeModeLight:
        case PPThemeModeDark:
            return (PPThemeMode)rawValue;
        default:
            return PPThemeModeSystem;
    }
}

- (void)setThemeModeAndPersist:(PPThemeMode)mode {
    self.themeMode = mode;
    [[NSUserDefaults standardUserDefaults] setInteger:mode forKey:PPThemePreferenceKey];
    [self applyTheme];
    [self refreshThemeMenuState];
}

- (void)applyTheme {
    NSAppearance *appearance = nil;
    switch (self.themeMode) {
        case PPThemeModeLight:
            appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
            break;
        case PPThemeModeDark:
            appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
            break;
        case PPThemeModeSystem:
        default:
            appearance = nil;
            break;
    }

    self.window.appearance = appearance;
    self.textView.appearance = appearance;
    [self.textView.enclosingScrollView setAppearance:appearance];
}

- (void)refreshThemeMenuState {
    NSMenu *mainMenu = NSApp.mainMenu;
    for (NSMenuItem *topLevelItem in mainMenu.itemArray) {
        if ([topLevelItem.title isEqualToString:@"View"]) {
            for (NSMenuItem *item in topLevelItem.submenu.itemArray) {
                if ([item.title isEqualToString:@"Theme"]) {
                    for (NSMenuItem *themeItem in item.submenu.itemArray) {
                        themeItem.state = (themeItem.tag == self.themeMode) ? NSControlStateValueOn : NSControlStateValueOff;
                    }
                }
            }
        }
    }
}

- (BOOL)saveCurrentDocumentIfPossible {
    if (self.currentPath.length == 0) {
        return [self promptForSavePathAndSave];
    }
    return [self saveText:self.textView.string toPath:self.currentPath];
}

- (BOOL)saveText:(NSString *)text toPath:(NSString *)path {
    NSData *textData = [text dataUsingEncoding:NSUTF8StringEncoding];
    NSData *pathData = [path dataUsingEncoding:NSUTF8StringEncoding];
    BOOL ok = np_save_note(pathData.bytes, pathData.length, textData.bytes ?: "", textData.length);
    if (ok) {
        self.currentPath = path;
        self.dirty = NO;
        [self updateWindowTitle];
    } else {
        NSBeep();
    }
    return ok;
}

- (IBAction)newDocument:(id)sender {
    (void)sender;
    self.textView.string = @"";
    self.dirty = YES;
    NPBuffer defaultPathBuffer = np_default_note_path();
    if (defaultPathBuffer.ok) {
        self.currentPath = [[NSString alloc] initWithBytes:defaultPathBuffer.ptr
                                                    length:defaultPathBuffer.len
                                                  encoding:NSUTF8StringEncoding];
        np_free(defaultPathBuffer.ptr);
    }
    [self saveCurrentDocumentIfPossible];
}

- (IBAction)openDocument:(id)sender {
    (void)sender;
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.canChooseDirectories = NO;
    panel.canChooseFiles = YES;
    panel.allowsMultipleSelection = NO;
    if ([panel runModal] == NSModalResponseOK) {
        NSURL *url = panel.URL;
        if (url.path.length > 0) {
            [self loadUserSelectedPath:url.path];
        }
    }
}

- (IBAction)saveDocument:(id)sender {
    (void)sender;
    [self saveCurrentDocumentIfPossible];
}

- (BOOL)promptForSavePathAndSave {
    NSSavePanel *panel = [NSSavePanel savePanel];
    panel.nameFieldStringValue = self.currentPath.lastPathComponent ?: @"note.txt";
    if ([panel runModal] == NSModalResponseOK) {
        NSURL *url = panel.URL;
        if (url.path.length > 0) {
            return [self saveText:self.textView.string toPath:url.path];
        }
    }
    return NO;
}

- (IBAction)saveDocumentAs:(id)sender {
    (void)sender;
    [self promptForSavePathAndSave];
}

- (IBAction)setThemeSystem:(id)sender {
    (void)sender;
    [self setThemeModeAndPersist:PPThemeModeSystem];
}

- (IBAction)setThemeLight:(id)sender {
    (void)sender;
    [self setThemeModeAndPersist:PPThemeModeLight];
}

- (IBAction)setThemeDark:(id)sender {
    (void)sender;
    [self setThemeModeAndPersist:PPThemeModeDark];
}

- (BOOL)application:(NSApplication *)application openFile:(NSString *)filename {
    (void)application;
    if (self.window == nil) {
        self.pendingInitialPath = filename;
        return YES;
    }
    return [self loadUserSelectedPath:filename];
}

@end

int main(int argc, const char *argv[]) {
    (void)argc;
    (void)argv;
    @autoreleasepool {
        NSApplication *app = [NSApplication sharedApplication];
        AppDelegate *delegate = [[AppDelegate alloc] init];
        if (argc > 1 && argv[1] != NULL) {
            delegate.pendingInitialPath = [[NSString alloc] initWithUTF8String:argv[1]];
        }
        app.delegate = delegate;
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        [app activateIgnoringOtherApps:YES];
        [app run];
    }
    return 0;
}
