package com.gabrielsantoslima.r2p.util

import android.util.Log

/** Small structured logging wrapper used by the Android client. */
object AppLog {
    private const val TAG = "r2p"

    fun info(event: String, vararg fields: Pair<String, Any?>) {
        Log.i(TAG, format(event, fields))
    }

    fun error(event: String, vararg fields: Pair<String, Any?>) {
        Log.e(TAG, format(event, fields))
    }

    private fun format(event: String, fields: Array<out Pair<String, Any?>>): String = buildString {
        append("event=").append(event)
        for ((key, value) in fields) {
            append(' ').append(key).append('=').append(value)
        }
    }
}
