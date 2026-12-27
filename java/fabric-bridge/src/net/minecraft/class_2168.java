package net.minecraft;

/**
 * Minimal intermediary-named command source stack ({@code net.minecraft.class_2168}) handed to
 * Brigadier commands registered through Fabric API's {@code CommandRegistrationCallback}. The
 * bridge fills in the sender's name, UUID and whether it is a player; feedback sent by commands
 * is collected so the bridge can return it as the reply.
 */
public final class class_2168 {
  private final String senderName;
  private final String senderUuid;
  private final boolean player;
  private final StringBuilder feedback = new StringBuilder();

  public class_2168(String senderName, String senderUuid, boolean player) {
    this.senderName = senderName == null ? "Server" : senderName;
    this.senderUuid = senderUuid == null ? "" : senderUuid;
    this.player = player;
  }

  /** {@code CommandSourceStack.getTextName()}. */
  public String method_9215() {
    return senderName;
  }

  /** {@code CommandSourceStack.isPlayer()}. */
  public boolean method_9259() {
    return player;
  }

  public String soulshaleSenderUuid() {
    return senderUuid;
  }

  public String soulshaleFeedback() {
    return feedback.toString();
  }

  public void soulshaleAppendFeedback(String message) {
    if (message == null || message.isEmpty()) {
      return;
    }
    if (feedback.length() > 0) {
      feedback.append('\n');
    }
    feedback.append(message);
  }
}
