# Writes the first email to one broker, or the text for its website form, with the
# functions of the Python tool.
#
# The "fdb_write_letters" request finds brokers by a part of their name, so it can
# select a different broker than the user did. This script needs the full name.
# It sends nothing.

import json
import sys

from fuck_data_brokers import errors, storage, tracker

wanted = json.load(sys.stdin)
name = wanted['broker']
try:
    with storage.one_at_a_time():
        state = storage.load()
        keys = {key for key, broker in state['brokers'].items() if broker['name'] == name}
        # `match` tells the tool that the user selected this broker by its name.
        # Without that, it does not write to some groups of companies.
        written = tracker.prepare(state, 1, match=name, keys=keys, forms=wanted['form'])
        storage.save(state)
        answer = {'written': len(written)}
except errors.Oops as problem:
    answer = {'error': str(problem)}
print(json.dumps(answer))
