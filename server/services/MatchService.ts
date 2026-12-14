/**
 * MatchService - Match history queries
 */

import { eq, desc } from 'drizzle-orm';
import { db } from '../db/client';
import { matches, matchParticipants, players } from '../db/schema';

export class MatchService {
  async getMatchHistory(playerId: string, limit: number = 20, offset: number = 0) {
    const results = await db
      .select({
        matchId: matches.id,
        lobbyCode: matches.lobbyCode,
        mapSize: matches.mapSize,
        biome: matches.biome,
        startedAt: matches.startedAt,
        endedAt: matches.endedAt,
        durationSeconds: matches.durationSeconds,
        winningTeam: matches.winningTeam,
        status: matches.status,
        team: matchParticipants.team,
        kills: matchParticipants.kills,
        deaths: matchParticipants.deaths,
        pointsCaptured: matchParticipants.pointsCaptured,
        isWinner: matchParticipants.isWinner,
      })
      .from(matchParticipants)
      .innerJoin(matches, eq(matchParticipants.matchId, matches.id))
      .where(eq(matchParticipants.playerId, playerId))
      .orderBy(desc(matches.startedAt))
      .limit(limit)
      .offset(offset);

    return { matches: results };
  }

  async getMatchDetails(matchId: string) {
    const [match] = await db
      .select()
      .from(matches)
      .where(eq(matches.id, matchId))
      .limit(1);

    if (!match) {
      return { error: 'Match not found' };
    }

    const participants = await db
      .select({
        playerId: matchParticipants.playerId,
        playerName: players.displayName,
        team: matchParticipants.team,
        kills: matchParticipants.kills,
        deaths: matchParticipants.deaths,
        pointsCaptured: matchParticipants.pointsCaptured,
        creditsSpent: matchParticipants.creditsSpent,
        isWinner: matchParticipants.isWinner,
      })
      .from(matchParticipants)
      .innerJoin(players, eq(matchParticipants.playerId, players.id))
      .where(eq(matchParticipants.matchId, matchId));

    return { match, participants };
  }
}

export const matchService = new MatchService();
