// NSBundle's classNamed: requires a class defined in the AU's own image.
// ARC balances the retained Rust view and returns it autoreleased to the host.
#import <AppKit/NSView.h>
#import <AudioToolbox/AUCocoaUIView.h>

extern NSView *rsAirwindowsConsolidatedCreateCocoaView(AudioUnit unit, NSSize preferredSize) NS_RETURNS_RETAINED;

@interface RSConsolidatedCocoaFactory : NSObject <AUCocoaUIBase>
@end

@implementation RSConsolidatedCocoaFactory
- (unsigned)interfaceVersion
{
    return 0;
}
- (NSString *)description
{
    return @"rsAirwindowsConsolidated";
}

- (NSView *)uiViewForAudioUnit:(AudioUnit)unit withSize:(NSSize)preferredSize
{
    return rsAirwindowsConsolidatedCreateCocoaView(unit, preferredSize);
}
@end
