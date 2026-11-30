package dev.erosion.contacts;

import android.app.Activity;
import android.content.Intent;
import android.database.Cursor;
import android.provider.ContactsContract.Contacts;
import dev.erosion.host.NativePlugins;

public final class ContactPicker implements NativePlugins.Handler {
    public void start(Activity host, String method, Object payload, NativePlugins.Call call) {
        if (!"pick".equals(method)) { call.end("unavailable"); return; }
        Intent pick = new Intent(Intent.ACTION_PICK, Contacts.CONTENT_URI);
        call.launch(pick, (status, data) -> {
            if (status == Activity.RESULT_CANCELED) { call.end("canceled"); return; }
            if (status != Activity.RESULT_OK || data == null || data.getData() == null) {
                call.end("failed"); return;
            }
            try (Cursor cursor = host.getContentResolver().query(data.getData(),
                    new String[]{Contacts.DISPLAY_NAME}, null, null, null)) {
                if (cursor == null || !cursor.moveToFirst() || cursor.isNull(0)) call.end("failed");
                else call.succeed(cursor.getString(0));
            }
        });
    }
}
