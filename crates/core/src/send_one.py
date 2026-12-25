# Sends one email with the functions of the Python tool.
#
# The "fdb_send" request of the tool sends all emails that wait. In Retract, the
# user looks at one email and sends that one. So this script asks the tool for
# its list, keeps only the email from stdin, and lets the tool do the rest: the
# connection, the sending and the records.

import json
import smtplib
import sys

from fuck_data_brokers import errors, outbound, storage, tracker

wanted = json.load(sys.stdin)
everything = tracker.send_queue


def only_the_wanted_one(state, *_args, **_options):
    # Compare the text and the address too. The user agreed to send exactly
    # what was in the window.
    found = [item for item in everything(state, sys.maxsize)
             if all(item[key] == value for key, value in wanted.items())]
    if len(found) != 1:
        raise errors.Oops('This email changed, or it is not there now. Nothing was sent.')
    return found


tracker.send_queue = only_the_wanted_one
try:
    with storage.one_at_a_time():
        state = storage.load()
        # The tool saves the record at the moment that the mail server accepts it.
        answer = {'sent': tracker.send_all(state)}
        storage.save(state)
except errors.Oops as problem:
    answer = {'error': str(problem)}
except (OSError, smtplib.SMTPException) as problem:
    answer = {'error': outbound.explain(problem)}
print(json.dumps(answer))
