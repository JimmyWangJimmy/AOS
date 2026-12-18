// Quarantine mode. Inspect connection identity only. No TLS interception or payload parsing.
#import <Foundation/Foundation.h>
#import <NetworkExtension/NetworkExtension.h>
#import <libproc.h>
#import "Rules.h"

static const char *pathForToken(NSData *data, char *path) {
    audit_token_t token;
    if (data.length != sizeof(token)) return NULL;
    [data getBytes:&token length:sizeof(token)];
    return proc_pidpath_audittoken(&token, path, PROC_PIDPATHINFO_MAXSIZE) > 0 ? path : NULL;
}

@interface AOSNetworkFilter : NEFilterDataProvider
@end
@implementation AOSNetworkFilter
- (void)startFilterWithCompletionHandler:(void (^)(NSError *))completionHandler {
    NEFilterSettings *settings = [[NEFilterSettings alloc] initWithRules:@[]
                                                          defaultAction:NEFilterActionFilterData];
    [self applySettings:settings completionHandler:completionHandler];
}
- (NEFilterNewFlowVerdict *)handleNewFlow:(NEFilterFlow *)flow {
    char app[PROC_PIDPATHINFO_MAXSIZE] = {0};
    char process[PROC_PIDPATHINFO_MAXSIZE] = {0};
    const bool blocked = block_flow(flow.direction == NETrafficDirectionOutbound,
                                    pathForToken(flow.sourceAppAuditToken, app),
                                    pathForToken(flow.sourceProcessAuditToken, process));
    return blocked ? [NEFilterNewFlowVerdict dropVerdict] : [NEFilterNewFlowVerdict allowVerdict];
}
@end

int main(void) {
    @autoreleasepool {
        [NEProvider startSystemExtensionMode];
    }
    dispatch_main();
}
