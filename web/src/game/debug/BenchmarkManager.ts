import type { Game } from '../../core/Game';
import * as THREE from 'three';
import { FrameTimings } from './FrameTimings';
import { ScreenType } from '../../core/ScreenManager';

export interface BenchmarkStats {
    minFps: number;
    maxFps: number;
    avgFps: number;
    totalFrames: number;
    duration: number;
    samples: number[];
    p95FrameMs: number;
}

export interface BenchmarkResults extends BenchmarkStats {
    isComplete: boolean;
    isRunning: boolean;
}

export type RandomSource = () => number;

export class BenchmarkManager {
    private game: Game;
    private readonly rng: RandomSource;
    private running = false;
    private hasCompleted = false;
    private timeElapsed = 0;
    private maxDuration = 30; // 30 seconds test
    private stats: BenchmarkStats = {
        minFps: Infinity,
        maxFps: 0,
        avgFps: 0,
        totalFrames: 0,
        duration: 0,
        p95FrameMs: 0,
        samples: []
    };

    // FPS sampling
    private lastFpsSampleTime = 0;
    private frameCount = 0;
    private timings = new FrameTimings(7200);
    private loading = false;

    constructor(game: Game, rng: RandomSource) {
        this.game = game;
        this.rng = rng;
    }

    /**
     * Start the benchmark scenario
     */
    public async startBenchmark(): Promise<void> {
        if (this.running || this.loading) return;

        console.log('BENCHMARK: Starting performance benchmark...');
        this.loading = true;
        this.timings = new FrameTimings(7200);
        this.hasCompleted = false;
        this.timeElapsed = 0;
        this.frameCount = 0;
        this.lastFpsSampleTime = 0;
        this.stats = {
            minFps: Infinity,
            maxFps: 0,
            avgFps: 0,
            totalFrames: 0,
            duration: 0,
            p95FrameMs: 0,
            samples: []
        };

        try {
            await this.game.startSkirmish(
                { id: 'benchmark', name: 'Benchmark', divisionId: 'test', units: [], activationPoints: 0 },
                'medium', 67890,
                [{ type: 'YOU', difficulty: 'Medium' }],
                [{ type: 'CPU', difficulty: 'Medium' }]
            );
            this.game.cameraController.setHeight(185);
            this.game.cameraController.setPosition(0, 0, true);
            this.game.unitManager.destroyAllUnits();
            this.spawnBenchmarkUnits();
            this.game.screenManager.switchTo(ScreenType.Battle);
            this.game.startBattle();
            this.engageArmies();
            this.running = true;
        } finally {
            this.loading = false;
        }

        console.log('BENCHMARK: Scenario loaded. Measuring...');
    }

    /**
     * Update benchmark logic (called from Game loop)
     */
    public update(dt: number): void {
        if (!this.running || !this.game.multiplayerBattleSync.getServerTick() || dt <= 0) return;
        this.timings.record(dt * 1000);
        this.stats.totalFrames++;
        this.timeElapsed += dt;
        this.stats.avgFps = this.stats.totalFrames / this.timeElapsed;
        this.frameCount++;

        // Sample FPS every 0.5s
        if (this.timeElapsed - this.lastFpsSampleTime >= 0.5) {
            const fps = this.frameCount / (this.timeElapsed - this.lastFpsSampleTime);
            this.stats.samples.push(fps);
            this.stats.minFps = Math.min(this.stats.minFps, fps);
            this.stats.maxFps = Math.max(this.stats.maxFps, fps);

            this.frameCount = 0;
            this.lastFpsSampleTime = this.timeElapsed;

            console.log(`BENCHMARK: ${this.timeElapsed.toFixed(1)}s - FPS: ${Math.round(fps)}`);
        }

        // End benchmark
        if (this.timeElapsed >= this.maxDuration) {
            this.stopBenchmark();
        }
    }

    /**
     * Stop benchmark and report
     */
    public stopBenchmark(): void {
        this.running = false;
        this.hasCompleted = true;

        // Calculate average
        if (!this.stats.samples.length) this.stats.minFps = this.stats.maxFps = this.stats.avgFps;
        this.stats.p95FrameMs = this.timings.p95();
        this.stats.duration = this.timeElapsed;

        console.log('----------------------------------------');
        console.log('BENCHMARK COMPLETE');
        console.log('----------------------------------------');
        console.log(`Duration: ${this.stats.duration.toFixed(1)}s`);
        console.log(`Min FPS:  ${this.stats.minFps.toFixed(1)}`);
        console.log(`Max FPS:  ${this.stats.maxFps.toFixed(1)}`);
        console.log(`Avg FPS:  ${this.stats.avgFps.toFixed(1)}`);
        console.log('----------------------------------------');

        // Display on screen
        this.showResults();
    }

    /**
     * Get current benchmark status
     * @returns True if benchmark is currently running
     */
    public isBenchmarkRunning(): boolean {
        return this.running;
    }

    /**
     * Get benchmark results for programmatic access
     * Returns a copy of the stats to prevent external mutation
     * @returns BenchmarkResults containing FPS stats and status
     */
    public getResults(): BenchmarkResults {
        return {
            minFps: this.stats.minFps === Infinity ? 0 : this.stats.minFps,
            maxFps: this.stats.maxFps,
            avgFps: this.stats.avgFps,
            totalFrames: this.stats.totalFrames,
            duration: this.timeElapsed,
            p95FrameMs: this.timings.p95(),
            samples: [...this.stats.samples],
            isComplete: this.hasCompleted,
            isRunning: this.running
        };
    }

    private spawnBenchmarkUnits(): void {
        const unitCount = 50; // Per team
        const spread = 80;

        // Spawn Blue Team (Player) - Left side
        for (let i = 0; i < unitCount; i++) {
            const x = -100 + (this.rng() - 0.5) * spread;
            const z = (this.rng() - 0.5) * spread;
            const type = this.rng() > 0.7 ? 'tank' : 'riflemen'; // Mix of tanks and infantry

            const terrainHeight = this.game.getElevationAt(x, z);

            this.game.unitManager.spawnUnit({
                position: new THREE.Vector3(x, terrainHeight, z),
                team: 'player',
                ownerId: 'player',
                unitType: type === 'tank' ? 'vanguard_hunter_tank' : 'vanguard_infantry',
            });
        }

        // Spawn Red Team (Enemy) - Right side
        for (let i = 0; i < unitCount; i++) {
            const x = 100 + (this.rng() - 0.5) * spread;
            const z = (this.rng() - 0.5) * spread;
            const type = this.rng() > 0.7 ? 'tank' : 'riflemen';

            const terrainHeight = this.game.getElevationAt(x, z);

            this.game.unitManager.spawnUnit({
                position: new THREE.Vector3(x, terrainHeight, z),
                team: 'enemy',
                ownerId: 'enemy1',
                unitType: type === 'tank' ? 'vanguard_hunter_tank' : 'vanguard_infantry',
            });
        }
    }

    private engageArmies(): void {
        const playerUnits = this.game.unitManager.getAllUnits('player');


        // All player units attack move to center right
        const playerTargetHeight = this.game.getElevationAt(100, 0);
        this.game.unitManager.issueAttackMoveCommand(playerUnits, new THREE.Vector3(100, playerTargetHeight, 0), false);

        // The simulated CPU directs its own fifty units.
    }

    private showResults(): void {
        const div = document.createElement('div');
        div.style.position = 'fixed';
        div.style.top = '50%';
        div.style.left = '50%';
        div.style.transform = 'translate(-50%, -50%)';
        div.style.backgroundColor = 'rgba(0,0,0,0.9)';
        div.style.color = '#00ff00';
        div.style.padding = '20px';
        div.style.fontFamily = 'monospace';
        div.style.fontSize = '20px';
        div.style.zIndex = '10000';
        div.style.border = '2px solid #00ff00';

        div.innerHTML = `
      <h1>BENCHMARK RESULTS</h1>
      <p>Min FPS: ${this.stats.minFps.toFixed(1)}</p>
      <p>Avg FPS: ${this.stats.avgFps.toFixed(1)}</p>
      <p>95th percentile frame time ${this.stats.p95FrameMs.toFixed(1)} ms</p>
      <p>Max FPS: ${this.stats.maxFps.toFixed(1)}</p>
      <button type="button">Close</button>
    `;

        div.querySelector('button')!.addEventListener('click', () => div.remove(), {once:true});
        document.body.appendChild(div);
    }
}
