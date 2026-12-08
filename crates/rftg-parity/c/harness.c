/* Test harness around the original C engine + AI. */
#include "rftg.h"

/* Frontend hooks required by the engine (same as learner.c). */
void display_error(char *msg) { fprintf(stderr, "%s", msg); }
void message_add(game *g, char *msg) { }
void message_add_formatted(game *g, char *msg, char *tag) { }
int game_rand(game *g) { return simple_rand(&g->random_seed); }

#define LOG_MAX 65536

static game my_game;
static int cards_loaded;
static int logs[MAX_PLAYER][LOG_MAX];

/* Load cards once. */
static void load(void)
{
	if (!cards_loaded)
	{
		if (read_cards(NULL) < 0) abort();
		cards_loaded = 1;
	}
}

/*
 * Play one full AI game.
 *
 * Outputs per player: choice log (copied into out_logs[p * log_cap ...]),
 * its size, and final VP. Returns the number of rounds played.
 */
int rftg_c_play_ai(int expanded, int num_players, int advanced,
                   unsigned int seed, double factor,
                   int *out_logs, int log_cap, int *out_sizes,
                   int *out_vp, int *out_winner)
{
	int i, j;
	static char *names[MAX_PLAYER] = {"Player 0", "Player 1", "Player 2",
	                                  "Player 3", "Player 4", "Player 5"};

	load();

	memset(&my_game, 0, sizeof(my_game));
	my_game.num_players = num_players;
	my_game.expanded = expanded;
	my_game.advanced = advanced;
	my_game.promo = 0;
	my_game.goal_disabled = 0;
	my_game.takeover_disabled = 0;
	my_game.camp = NULL;
	my_game.random_seed = seed;

	for (i = 0; i < num_players; i++)
	{
		my_game.p[i].name = names[i];
		my_game.p[i].control = &ai_func;
		my_game.p[i].control->init(&my_game, i, factor);
		my_game.p[i].choice_log = logs[i];
		my_game.p[i].choice_size = 0;
		my_game.p[i].choice_pos = 0;
	}

	init_game(&my_game);
	my_game.session_id = -2;
	begin_game(&my_game);
	while (game_round(&my_game));
	score_game(&my_game);
	declare_winner(&my_game);

	for (i = 0; i < num_players; i++)
	{
		int k;

		my_game.p[i].control->game_over(&my_game, i);

		/* Players may have been rotated: report by original seat. */
		k = my_game.p[i].name[7] - '0';
		out_sizes[k] = my_game.p[i].choice_size;
		if (out_sizes[k] > log_cap) abort();
		for (j = 0; j < out_sizes[k]; j++)
			out_logs[k * log_cap + j] = my_game.p[i].choice_log[j];
		out_vp[k] = my_game.p[i].end_vp;
		out_winner[k] = my_game.p[i].winner;
	}

	return my_game.round;
}

/* Dump a canonical state digest of the last game into buf. */
int rftg_c_digest(char *buf, int cap)
{
	int i, n = 0;
	game *g = &my_game;

	n += snprintf(buf + n, cap - n, "round=%d vp_pool=%d over=%d\n",
	              g->round, g->vp_pool, g->game_over);
	for (i = 0; i < g->num_players; i++)
	{
		player *p = &g->p[i];
		n += snprintf(buf + n, cap - n,
		              "p%d vp=%d goal_vp=%d end_vp=%d prestige=%d winner=%d\n",
		              i, p->vp, p->goal_vp, p->end_vp, p->prestige,
		              p->winner);
	}
	for (i = 0; i < g->deck_size; i++)
	{
		card *c = &g->deck[i];
		n += snprintf(buf + n, cap - n, "c%d %d %d %d %d %d\n", i,
		              c->owner, c->where, c->num_goods, c->covering,
		              c->order);
	}
	return n;
}
