package messaging

import (
	"errors"
	"time"

	"github.com/nats-io/nats.go/jetstream"
	"github.com/sirupsen/logrus"
)

const (
	HANDLE_MESSAGE_TIMEOUT = 20 * time.Minute
	IN_PROGRESS_INTERVAL   = DEFAULT_ACK_WAIT / 6
)

func ConsumeWithInProgressAcks(
	cons jetstream.Consumer,
	handleMessage func(*logrus.Entry, jetstream.Msg) error,
) error {
	_, err := cons.Consume(func(msg jetstream.Msg) {
		go consumeMessageWithInProgressAcks(cons, handleMessage, msg)
	})

	return err
}

func ConsumeWithInProgressAcksSequentially(
	cons jetstream.Consumer,
	handleMessage func(*logrus.Entry, jetstream.Msg) error,
) error {
	_, err := cons.Consume(func(msg jetstream.Msg) {
		consumeMessageWithInProgressAcks(cons, handleMessage, msg)
	})

	return err
}

func consumeMessageWithInProgressAcks(
	cons jetstream.Consumer,
	handleMessage func(*logrus.Entry, jetstream.Msg) error,
	msg jetstream.Msg,
) {
	logger := logrus.WithField("request", string(msg.Data()))

	done := make(chan struct{}, 1)
	go func() {
		err := handleMessage(logger, msg)
		if err != nil {
			logger.
				WithError(err).
				Error("could not handle message")
			LoggedNak(logger, msg)

			done <- struct{}{}
			return
		}

		if err := msg.Ack(); err != nil && !errors.Is(err, jetstream.ErrMsgAlreadyAckd) {
			logger.
				WithError(err).
				Error("could not ack message")
		}

		done <- struct{}{}
	}()

	timeout := time.NewTimer(HANDLE_MESSAGE_TIMEOUT)
	defer timeout.Stop()

	inProgressTimer := time.NewTicker(IN_PROGRESS_INTERVAL)
	defer inProgressTimer.Stop()
Loop:
	for {
		select {
		case <-done:
			break Loop
		case <-inProgressTimer.C:
			if err := msg.InProgress(); err != nil {
				logger.
					WithError(err).
					Warn("could not send in-progress")
			}
		case <-timeout.C:
			logger.Warn("handling message timed out")
			LoggedNak(logger, msg)
			break Loop
		}
	}
}
