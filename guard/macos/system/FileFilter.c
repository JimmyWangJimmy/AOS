// Endpoint Security target. Requires Apple-approved entitlements and system consent.
#include <EndpointSecurity/EndpointSecurity.h>
#include <dispatch/dispatch.h>
#include <libproc.h>
#include <stdint.h>
#include <stdio.h>
#include <sys/param.h>
#include "Rules.h"

static bool responsible(const es_message_t *msg) {
    if (msg->version < 4) return false;
    char path[PROC_PIDPATHINFO_MAXSIZE] = {0};
    audit_token_t token = msg->process->responsible_audit_token;
    return proc_pidpath_audittoken(&token, path, sizeof(path)) > 0 && enrolled(path);
}

static bool deny(const es_message_t *msg) {
    if (msg->process->is_es_client) return false;
    const es_file_t *file = msg->event.open.file;
    // ES string tokens are null-terminated. Do not query process identity on
    // ordinary opens. The handler must reply before the kernel deadline.
    if (!file->path_truncated && !sensitive(file->path.data)) return false;
    const bool matched = enrolled(msg->process->executable->path.data) || responsible(msg);
    return block_open(matched, file->path.data, file->path_truncated);
}

int main(void) {
    es_client_t *client = NULL;
    es_new_client_result_t result = es_new_client(&client, ^(es_client_t *c, const es_message_t *m) {
        if (m->event_type != ES_EVENT_TYPE_AUTH_OPEN) return;
        const uint32_t allowed = deny(m) ? 0 : UINT32_MAX;
        es_respond_flags_result(c, m, allowed, false);
    });
    if (result != ES_NEW_CLIENT_RESULT_SUCCESS) {
        fprintf(stderr, "Endpoint Security unavailable (%d)\n", result);
        return 1;
    }
    const es_event_type_t events[] = {ES_EVENT_TYPE_AUTH_OPEN};
    if (es_subscribe(client, events, 1) != ES_RETURN_SUCCESS) {
        es_delete_client(client);
        return 1;
    }
    dispatch_main();
}
