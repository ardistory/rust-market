package dev.rustmarket;

import org.json.JSONObject;

import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/** Minimal Telegram Bot API client used by the monitor service and the Settings test button. */
final class TelegramSender {
    private static final int CONNECT_TIMEOUT_MS = 10_000;
    private static final int READ_TIMEOUT_MS = 12_000;
    private static final int MAX_RESPONSE_CHARS = 64 * 1024;

    private TelegramSender() {}

    static final class Result {
        final boolean ok;
        final String message;

        Result(boolean ok, String message) {
            this.ok = ok;
            this.message = message;
        }
    }

    /** POSTs {@code text} to {@code chatId}; never logs or embeds the bot token in errors. */
    static Result send(String token, String chatId, String text) {
        String cleanToken = token == null ? "" : token.trim();
        String cleanChat = chatId == null ? "" : chatId.trim();
        if (cleanToken.isEmpty() || cleanChat.isEmpty()) {
            return new Result(false, "Token and chat ID are required");
        }
        if (cleanToken.length() > 200 || cleanChat.length() > 64) {
            return new Result(false, "Telegram settings are too long");
        }
        HttpURLConnection connection = null;
        try {
            URL url = new URL("https://api.telegram.org/bot" + cleanToken + "/sendMessage");
            connection = (HttpURLConnection) url.openConnection();
            connection.setRequestMethod("POST");
            connection.setConnectTimeout(CONNECT_TIMEOUT_MS);
            connection.setReadTimeout(READ_TIMEOUT_MS);
            connection.setDoOutput(true);
            connection.setRequestProperty("Content-Type", "application/json; charset=utf-8");
            connection.setRequestProperty("Accept", "application/json");
            JSONObject payload = new JSONObject();
            payload.put("chat_id", cleanChat);
            payload.put("text", text);
            byte[] body = payload.toString().getBytes(StandardCharsets.UTF_8);
            try (OutputStream out = connection.getOutputStream()) {
                out.write(body);
                out.flush();
            }
            int code = connection.getResponseCode();
            InputStream stream = code >= 200 && code < 300
                    ? connection.getInputStream()
                    : connection.getErrorStream();
            String response = readBounded(stream);
            boolean ok = false;
            String description = "";
            if (response != null && !response.isEmpty()) {
                try {
                    JSONObject obj = new JSONObject(response);
                    ok = obj.optBoolean("ok", false);
                    description = obj.optString("description", "");
                } catch (Exception ignored) {
                    // Non-JSON gateway response falls through to the HTTP status below.
                }
            }
            if (code >= 200 && code < 300 && ok) {
                return new Result(true, "Message sent");
            }
            if (!description.isEmpty()) {
                return new Result(false, description);
            }
            return new Result(false, "HTTP " + code);
        } catch (Exception e) {
            String message = e.getMessage();
            if (message == null || message.trim().isEmpty()) message = "Network error";
            return new Result(false, message.replace(cleanToken, "***"));
        } finally {
            if (connection != null) connection.disconnect();
        }
    }

    private static String readBounded(InputStream stream) throws Exception {
        if (stream == null) return "";
        try (BufferedReader reader = new BufferedReader(
                new InputStreamReader(stream, StandardCharsets.UTF_8))) {
            StringBuilder text = new StringBuilder();
            String line;
            while ((line = reader.readLine()) != null) {
                if (text.length() + line.length() > MAX_RESPONSE_CHARS) break;
                text.append(line);
            }
            return text.toString();
        }
    }
}
