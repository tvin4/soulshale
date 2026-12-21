package dev.soulshale.fabric.api.event;

/**
 * Fired for a player joining ({@code main} event) or leaving the Soulshale server. A Fabric mod
 * handler may change the join/leave message or cancel the event; Mixins may also alter this
 * class (it is loaded by Fabric's Knot class loader like the game classes).
 */
public final class PlayerJoinEvent {
  private final String playerName;
  private final String playerUuid;
  private String joinMessage;
  private boolean cancelled;

  public PlayerJoinEvent(String playerName, String playerUuid, String joinMessage) {
    this.playerName = playerName;
    this.playerUuid = playerUuid;
    this.joinMessage = joinMessage;
  }

  /** The player's name. */
  public String getPlayerName() {
    return playerName;
  }

  /** The player's UUID as a string. */
  public String getPlayerUuid() {
    return playerUuid;
  }

  /** The message shown to everyone, or empty for none. */
  public String getJoinMessage() {
    return joinMessage;
  }

  /** Replaces the message (empty hides it). */
  public void setJoinMessage(String message) {
    this.joinMessage = message == null ? "" : message;
  }

  public boolean isCancelled() {
    return cancelled;
  }

  public void setCancelled(boolean cancelled) {
    this.cancelled = cancelled;
  }
}
