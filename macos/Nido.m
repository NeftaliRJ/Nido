#import <Cocoa/Cocoa.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

// UI strings are written in English; translations live in Localization/<lang>.lproj.
#define L(s) NSLocalizedString(s, nil)

typedef NS_ENUM(NSInteger, VMState) { Off, Starting, Running, Paused, Stopping };

@interface Manager : NSObject <NSApplicationDelegate, NSWindowDelegate>
@property NSWindow *window;
@property NSTextField *status;
@property NSButton *startButton, *pauseButton, *stopButton;
@property NSTask *backend;
@property NSPipe *input;
@property NSFileHandle *reader;
@property NSMutableData *buffer;
@property NSString *errorDetail;
@property NSURL *logURL;
@property VMState state;
@property BOOL updating, quitAfterStop;
@end

@implementation Manager
- (NSTextField *)label:(NSString *)title size:(CGFloat)size weight:(NSFontWeight)weight {
    NSTextField *label = [NSTextField labelWithString:title];
    label.font = [NSFont systemFontOfSize:size weight:weight];
    return label;
}
- (NSButton *)button:(NSString *)title action:(SEL)action {
    NSButton *b = [NSButton buttonWithTitle:title target:self action:action];
    b.bezelStyle = NSBezelStyleRounded;
    b.controlSize = NSControlSizeLarge;
    return b;
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    NSMenu *menu = [NSMenu new];
    NSMenuItem *appItem = [NSMenuItem new];
    [menu addItem:appItem];
    NSMenu *appMenu = [NSMenu new];
    [appMenu addItemWithTitle:L(@"Quit Nido") action:@selector(terminate:) keyEquivalent:@"q"];
    appItem.submenu = appMenu;
    NSApp.mainMenu = menu;
    self.window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,490,290)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    self.window.delegate = self;
    self.window.title = @"Nido";
    self.window.releasedWhenClosed = NO;
    NSImageView *icon = [NSImageView imageViewWithImage:NSApp.applicationIconImage];
    [icon.widthAnchor constraintEqualToConstant:68].active = YES;
    [icon.heightAnchor constraintEqualToConstant:68].active = YES;
    NSTextField *title = [self label:@"Windows 11" size:25 weight:NSFontWeightSemibold];
    self.status = [self label:@"" size:14 weight:NSFontWeightMedium];
    self.status.textColor = NSColor.secondaryLabelColor;
    NSStackView *labels = [NSStackView stackViewWithViews:@[title,self.status]];
    labels.orientation = NSUserInterfaceLayoutOrientationVertical;
    labels.alignment = NSLayoutAttributeLeading;
    NSStackView *header = [NSStackView stackViewWithViews:@[icon,labels]];
    header.spacing = 16;
    NSTextField *spec = [self label:L(@"ARM64    ·    4 CPUs    ·    4 GiB RAM    ·    80 GiB") size:13 weight:NSFontWeightRegular];
    spec.textColor = NSColor.secondaryLabelColor;
    self.startButton = [self button:L(@"Start Windows") action:@selector(start:)];
    self.startButton.keyEquivalent = @"\r";
    self.pauseButton = [self button:L(@"Pause") action:@selector(toggle:)];
    self.stopButton = [self button:L(@"Shut Down") action:@selector(shutdown:)];
    NSStackView *buttons = [NSStackView stackViewWithViews:@[self.startButton,self.pauseButton,self.stopButton]];
    NSButton *gpu = [self button:L(@"Open a UTM Virtual Machine…") action:@selector(openGPU:)];
    NSStackView *panel = [NSStackView stackViewWithViews:@[header,spec,buttons,gpu]];
    panel.orientation = NSUserInterfaceLayoutOrientationVertical;
    panel.alignment = NSLayoutAttributeLeading;
    panel.spacing = 20;
    panel.translatesAutoresizingMaskIntoConstraints = NO;
    [self.window.contentView addSubview:panel];
    [NSLayoutConstraint activateConstraints:@[
        [panel.leadingAnchor constraintEqualToAnchor:self.window.contentView.leadingAnchor constant:32],
        [panel.centerYAnchor constraintEqualToAnchor:self.window.contentView.centerYAnchor]]];
    [self refresh:Off];
    [self.window center];
    [self.window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
}
- (BOOL)windowShouldClose:(NSWindow *)sender {
    [NSApp terminate:nil];
    return NO;
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)visible {
    [self.window makeKeyAndOrderFront:nil]; return YES;
}
- (void)refresh:(VMState)s {
    self.state = s;
    self.updating = NO;
    self.status.stringValue = @[L(@"Off"),L(@"Starting…"),L(@"Running"),L(@"Paused"),L(@"Waiting for Windows to shut down…")][s];
    self.startButton.enabled = s == Off;
    self.pauseButton.enabled = s == Running || s == Paused;
    self.pauseButton.title = s == Paused ? L(@"Resume") : L(@"Pause");
    self.stopButton.enabled = s == Running || s == Paused;
}
- (void)showError:(NSString *)detail {
    NSAlert *a = [NSAlert new];
    a.messageText = L(@"Nido couldn’t complete the operation");
    a.informativeText = detail;
    [a beginSheetModalForWindow:self.window completionHandler:nil];
}
- (void)openGPU:(id)sender {
    NSOpenPanel *panel = [NSOpenPanel openPanel];
    panel.allowedContentTypes = @[[UTType typeWithFilenameExtension:@"utm" conformingToType:UTTypePackage]];
    [panel beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse result) {
        if (result == NSModalResponseOK && ![NSWorkspace.sharedWorkspace openURL:panel.URL]) {
            [self showError:L(@"Install UTM to open this virtual machine.")];
        }
    }];
}
- (void)start:(id)sender {
    if (self.backend) return;
    NSFileManager *files = NSFileManager.defaultManager;
    NSURL *support = [files URLsForDirectory:NSApplicationSupportDirectory inDomains:NSUserDomainMask].firstObject;
    NSString *vm = [support URLByAppendingPathComponent:@"Nido/Windows11" isDirectory:YES].path;
    NSMutableArray *args = [@[@"windows",vm] mutableCopy];
    if (![files fileExistsAtPath:[vm stringByAppendingPathComponent:@"windows.qcow2"]]) {
        NSOpenPanel *panel = [NSOpenPanel openPanel];
        panel.title = L(@"Choose the Windows 11 ARM64 ISO");
        panel.allowedContentTypes = @[[UTType typeWithFilenameExtension:@"iso" conformingToType:UTTypeData]];
        if ([panel runModal] != NSModalResponseOK) return;
        [args addObject:panel.URL.path];
    }
    NSTask *task = [NSTask new];
    task.executableURL = [NSBundle.mainBundle URLForResource:@"nido" withExtension:nil];
    task.arguments = args;
    NSMutableDictionary *env = NSProcessInfo.processInfo.environment.mutableCopy;
    env[@"PATH"] = [@"/opt/homebrew/bin:/usr/local/bin:" stringByAppendingString:(env[@"PATH"] ?: @"/usr/bin:/bin")];
    NSURL *engine = [NSBundle.mainBundle URLForAuxiliaryExecutable:@"qemu-system-aarch64"];
    if (engine) env[@"NIDO_DISPLAY_ENGINE"] = engine.path;
    task.environment = env;
    NSPipe *output = [NSPipe pipe];
    self.input = [NSPipe pipe];
    task.standardInput = self.input;
    task.standardOutput = output;
    NSURL *logs = [NSFileManager.defaultManager URLsForDirectory:NSLibraryDirectory inDomains:NSUserDomainMask].firstObject;
    logs = [logs URLByAppendingPathComponent:@"Logs/Nido" isDirectory:YES];
    NSError *logError = nil;
    if (![NSFileManager.defaultManager createDirectoryAtURL:logs withIntermediateDirectories:YES attributes:nil error:&logError]) {
        [self showError:logError.localizedDescription]; return;
    }
    self.logURL = [logs URLByAppendingPathComponent:[NSString stringWithFormat:@"startup-%@.log", NSUUID.UUID.UUIDString]];
    if (![NSFileManager.defaultManager createFileAtPath:self.logURL.path contents:nil attributes:@{NSFilePosixPermissions:@0600}]) {
        [self showError:L(@"Couldn’t create the startup log.")]; return;
    }
    NSFileHandle *log = [NSFileHandle fileHandleForWritingToURL:self.logURL error:&logError];
    if (!log) { [self showError:logError.localizedDescription]; return; }
    task.standardError = log;
    self.errorDetail = @"";
    self.reader = output.fileHandleForReading;
    self.buffer = [NSMutableData data];
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(read:) name:NSFileHandleReadCompletionNotification object:self.reader];
    self.backend = task;
    [self refresh:Starting];
    task.terminationHandler = ^(NSTask *finished) {
        dispatch_async(dispatch_get_main_queue(), ^{
            if (self.backend != finished) return;
            [self finish];
            if (finished.terminationStatus != 0) {
                self.quitAfterStop = NO;
                NSString *details = [NSString stringWithContentsOfURL:self.logURL encoding:NSUTF8StringEncoding error:NULL];
                // The engine reports this in Spanish; it is matched, not shown.
                if ([details containsString:@"VM ocupada o inaccesible"] && [details containsString:@"would block"]) {
                    [self showError:L(@"Windows is already running in another Nido session. Use that window or shut down Windows from there.")];
                } else {
                    details = [details stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet];
                    if (details.length > 1300) details = [details substringFromIndex:details.length-1300];
                    [self showError:[NSString stringWithFormat:L(@"Engine (%d)\n%@\n\nLog: %@"),finished.terminationStatus,details ?: @"",self.logURL.path]];
                }
            } else if (self.quitAfterStop) { [NSApp terminate:nil]; }
        });
    };
    NSError *err = nil;
    if (![task launchAndReturnError:&err]) {
        [self finish]; [self showError:err.localizedDescription]; return;
    }
    [self.reader readInBackgroundAndNotify];
}
- (void)finish {
    [NSNotificationCenter.defaultCenter removeObserver:self name:NSFileHandleReadCompletionNotification object:self.reader];
    self.reader = nil; self.backend = nil; self.input = nil;
    [self refresh:Off];
}
- (void)read:(NSNotification *)note {
    NSData *data = note.userInfo[NSFileHandleNotificationDataItem];
    if (!data.length) return;
    [self.buffer appendData:data];
    NSData *newline = [@"\n" dataUsingEncoding:NSUTF8StringEncoding];
    while (self.buffer.length) {
        NSRange match = [self.buffer rangeOfData:newline options:0 range:NSMakeRange(0,self.buffer.length)];
        if (match.location == NSNotFound) break;
        NSData *line = [self.buffer subdataWithRange:NSMakeRange(0,match.location)];
        NSString *s = [[NSString alloc] initWithData:line encoding:NSUTF8StringEncoding];
        [self.buffer replaceBytesInRange:NSMakeRange(0,NSMaxRange(match)) withBytes:NULL length:0];
        // Status lines from the engine (a fixed protocol, not UI text).
        if ([s isEqual:@"En ejecución"]) [self refresh:Running];
        else if ([s isEqual:@"En pausa"]) [self refresh:Paused];
        else if ([s isEqual:@"Apagado solicitado"]) [self refresh:Stopping];
        else if (s.length) self.errorDetail = s;
    }
    [self.reader readInBackgroundAndNotify];
}
- (void)send:(NSString *)cmd {
    self.updating = YES;
    self.pauseButton.enabled = self.stopButton.enabled = NO;
    NSError *err = nil;
    if (![self.input.fileHandleForWriting writeData:[cmd dataUsingEncoding:NSUTF8StringEncoding] error:&err]) {
        [self refresh:self.state]; [self showError:err.localizedDescription];
    }
}
- (void)toggle:(id)sender {
    if (!self.updating && (self.state == Paused || self.state == Running))
        [self send:self.state == Paused ? @"r\n" : @"p\n"];
}
- (void)shutdown:(id)sender {
    if (!self.updating && (self.state == Running || self.state == Paused))
        [self send:self.state == Paused ? @"r\na\n" : @"a\n"];
}
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender {
    if (!self.backend) return NSTerminateNow;
    if (self.state == Starting || self.updating) { NSBeep(); return NSTerminateCancel; }
    if (self.state == Stopping) { self.quitAfterStop = YES; return NSTerminateCancel; }
    NSAlert *a = [NSAlert new]; a.messageText = L(@"Shut down Windows and quit Nido?");
    [a addButtonWithTitle:L(@"Keep Using Windows")]; [a addButtonWithTitle:L(@"Shut Down and Quit")];
    if ([a runModal] == NSAlertSecondButtonReturn) { self.quitAfterStop = YES; [self shutdown:nil]; }
    return NSTerminateCancel;
}
@end

#ifndef NIDO_TEST
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        __attribute__((objc_precise_lifetime)) Manager *manager = [Manager new];
        NSApp.delegate = manager;
        [NSApp run];
    }
    return 0;
}
#endif
