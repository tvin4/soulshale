package dev.soulshale.fabric.launch;

import java.io.ByteArrayOutputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;

/**
 * The protocol channel to the Soulshale host: one JSON object per line on the real standard
 * output. Standard output and standard error of the JVM (Fabric Loader's log, mod prints) are
 * captured line by line and sent as {@code host.log} notifications, so log text can never break a
 * protocol line.
 */
public final class ProtocolOut {
  private static final Object LOCK = new Object();
  private static final PrintStream REAL_OUT = System.out;

  private ProtocolOut() {}

  /** Writes one protocol line (no line breaks inside {@code json}). */
  public static void emit(String json) {
    synchronized (LOCK) {
      REAL_OUT.print(json);
      REAL_OUT.print('\n');
      REAL_OUT.flush();
    }
  }

  /** Sends a log line of {@code stream} ("out" or "err") to the host. */
  public static void log(String stream, String line) {
    emit("{\"method\":\"host.log\",\"params\":{\"stream\":\"" + stream + "\",\"line\":" + quote(line) + "}}");
  }

  /** Replaces {@code System.out} and {@code System.err} with line-to-protocol streams. */
  public static void install() {
    System.setOut(new PrintStream(new LineStream("out"), true, StandardCharsets.UTF_8));
    System.setErr(new PrintStream(new LineStream("err"), true, StandardCharsets.UTF_8));
  }

  /** A JSON string literal of {@code text}. */
  public static String quote(String text) {
    StringBuilder b = new StringBuilder(text.length() + 16);
    b.append('"');
    for (int i = 0; i < text.length(); i++) {
      char c = text.charAt(i);
      switch (c) {
        case '"' -> b.append("\\\"");
        case '\\' -> b.append("\\\\");
        case '\n' -> b.append("\\n");
        case '\r' -> b.append("\\r");
        case '\t' -> b.append("\\t");
        default -> {
          if (c < 0x20) {
            b.append(String.format("\\u%04x", (int) c));
          } else {
            b.append(c);
          }
        }
      }
    }
    b.append('"');
    return b.toString();
  }

  /** Splits written bytes into lines and sends each as a log notification. */
  private static final class LineStream extends OutputStream {
    private final String stream;
    private final ByteArrayOutputStream line = new ByteArrayOutputStream(256);

    LineStream(String stream) {
      this.stream = stream;
    }

    @Override
    public synchronized void write(int b) {
      if (b == '\n') {
        flushLine();
      } else if (b != '\r') {
        line.write(b);
      }
    }

    @Override
    public synchronized void write(byte[] bytes, int off, int len) {
      for (int i = 0; i < len; i++) {
        write(bytes[off + i]);
      }
    }

    @Override
    public synchronized void flush() {
      // Lines are sent when complete; a partial line stays buffered until its newline.
    }

    private void flushLine() {
      String text = line.toString(StandardCharsets.UTF_8);
      line.reset();
      log(stream, text);
    }
  }
}
